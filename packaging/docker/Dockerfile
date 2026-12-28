# syntax=docker/dockerfile:1
#
# The release workflow places the prebuilt static Linux binaries in
#   docker/linux-amd64/xdeck
#   docker/linux-arm64/xdeck
# before invoking `docker buildx build` with this Dockerfile.
FROM alpine:3.20

ARG TARGETARCH

RUN apk add --no-cache ca-certificates git openssh-client docker-cli \
    && adduser -D -h /home/xdeck xdeck

COPY docker/linux-${TARGETARCH}/xdeck /usr/local/bin/xdeck
RUN chmod 0755 /usr/local/bin/xdeck \
    && ln -sf xdeck /usr/local/bin/x

USER xdeck
ENV TERM=xterm-256color
WORKDIR /workspace

ENTRYPOINT ["xdeck"]
