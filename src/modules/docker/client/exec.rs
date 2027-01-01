use std::time::Duration;

use super::*;

impl DockerClient {
    pub async fn exec_command(&self, container_id: &str, command: &str) -> Result<String> {
        let exec = self
            .inner
            .create_exec(
                container_id,
                CreateExecOptions {
                    cmd: Some(vec![
                        "sh".to_string(),
                        "-c".to_string(),
                        command.to_string(),
                    ]),
                    attach_stdout: Some(true),
                    attach_stderr: Some(true),
                    ..Default::default()
                },
            )
            .await?;

        match self
            .inner
            .start_exec(
                &exec.id,
                Some(StartExecOptions {
                    detach: false,
                    tty: false,
                    ..Default::default()
                }),
            )
            .await?
        {
            StartExecResults::Attached { mut output, .. } => {
                let mut buf = String::new();
                while let Some(item) = output.next().await {
                    match item {
                        Ok(log) => buf.push_str(&log.to_string()),
                        Err(e) => return Err(e.into()),
                    }
                }
                Ok(buf)
            }
            StartExecResults::Detached => Ok(String::new()),
        }
    }

    pub async fn stream_stats(
        &self,
        container_id: String,
        tx: mpsc::UnboundedSender<Action>,
        cancel: CancellationToken,
    ) {
        let options = Some(StatsOptions {
            stream: true,
            one_shot: false,
        });
        let mut stream = self.inner.stats(&container_id, options);

        loop {
            tokio::select! {
                _ = cancel.cancelled() => break,
                item = stream.next() => {
                    match item {
                        Some(Ok(stats)) => {
                            let _ = tx.send(Action::Docker(DockerAction::StatsUpdated {
                                container_id: container_id.clone(),
                                result: Ok(ContainerStats::from_bollard(&stats)),
                            }));
                        }
                        Some(Err(e)) => {
                            let _ = tx.send(Action::Docker(DockerAction::StatsUpdated {
                                container_id: container_id.clone(),
                                result: Err(e.to_string()),
                            }));
                            break;
                        }
                        None => break,
                    }
                }
            }
        }
    }

    pub async fn stream_logs(
        &self,
        container_id: String,
        tx: mpsc::UnboundedSender<Action>,
        cancel: CancellationToken,
    ) {
        let options = Some(LogsOptions::<String> {
            follow: true,
            stdout: true,
            stderr: true,
            timestamps: false,
            tail: "200".to_string(),
            ..Default::default()
        });

        let mut stream = self.inner.logs(&container_id, options);
        let mut batch: Vec<String> = Vec::with_capacity(LOG_BATCH_MAX_LINES);

        let flush = |batch: &mut Vec<String>| {
            if batch.is_empty() {
                return;
            }
            let _ = tx.send(Action::Docker(DockerAction::LogLines {
                container_id: container_id.clone(),
                lines: std::mem::take(batch),
            }));
        };

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    flush(&mut batch);
                    break;
                }
                _ = tokio::time::sleep(Duration::from_millis(LOG_BATCH_FLUSH_MS)), if !batch.is_empty() => {
                    flush(&mut batch);
                }
                item = stream.next() => {
                    match item {
                        Some(Ok(output)) => {
                            let line = output.to_string().trim_end_matches(['\r', '\n']).to_string();
                            batch.push(line);
                            if batch.len() >= LOG_BATCH_MAX_LINES {
                                flush(&mut batch);
                            }
                        }
                        Some(Err(e)) => {
                            flush(&mut batch);
                            let _ = tx.send(Action::Docker(DockerAction::LogStreamEnded {
                                container_id: container_id.clone(),
                                error: Some(e.to_string()),
                            }));
                            break;
                        }
                        None => {
                            flush(&mut batch);
                            let _ = tx.send(Action::Docker(DockerAction::LogStreamEnded {
                                container_id: container_id.clone(),
                                error: None,
                            }));
                            break;
                        }
                    }
                }
            }
        }
    }
}
