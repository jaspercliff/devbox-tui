# syntax=docker/dockerfile:1
#
# The release workflow places the prebuilt static Linux binaries in
#   docker/linux-amd64/devbox-tui
#   docker/linux-arm64/devbox-tui
# before invoking `docker buildx build` with this Dockerfile.
FROM alpine:3.20

ARG TARGETARCH

RUN apk add --no-cache ca-certificates git openssh-client docker-cli \
    && adduser -D -h /home/devbox devbox

COPY docker/linux-${TARGETARCH}/devbox-tui /usr/local/bin/devbox-tui
RUN chmod 0755 /usr/local/bin/devbox-tui \
    && ln -sf devbox-tui /usr/local/bin/x

USER devbox
ENV TERM=xterm-256color
WORKDIR /workspace

ENTRYPOINT ["devbox-tui"]
