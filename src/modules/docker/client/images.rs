use super::*;

impl DockerClient {
    pub async fn pull_image(
        &self,
        image: String,
        tx: mpsc::UnboundedSender<Action>,
        cancel: CancellationToken,
    ) {
        let options = Some(CreateImageOptions::<String> {
            from_image: image.clone(),
            ..Default::default()
        });
        let mut stream = self.inner.create_image(options, None, None);
        let mut last_status = String::new();

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = tx.send(Action::Docker(DockerAction::PullFinished {
                        image,
                        result: Err("Pull cancelled".to_string()),
                    }));
                    return;
                }
                item = stream.next() => {
                    match item {
                        Some(Ok(info)) => {
                            let status = match (&info.status, &info.progress) {
                                (Some(s), Some(p)) if !p.is_empty() => format!("{s} {p}"),
                                (Some(s), _) => s.clone(),
                                _ => continue,
                            };
                            if status != last_status {
                                last_status = status.clone();
                                let _ = tx.send(Action::Docker(DockerAction::PullProgress {
                                    image: image.clone(),
                                    status,
                                }));
                            }
                        }
                        Some(Err(e)) => {
                            let _ = tx.send(Action::Docker(DockerAction::PullFinished {
                                image,
                                result: Err(e.to_string()),
                            }));
                            return;
                        }
                        None => {
                            let _ = tx.send(Action::Docker(DockerAction::PullFinished {
                                image,
                                result: Ok(()),
                            }));
                            return;
                        }
                    }
                }
            }
        }
    }
}
