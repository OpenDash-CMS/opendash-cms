# syntax=docker/dockerfile:1.7
FROM --platform=$BUILDPLATFORM alpine:3.21 AS prep
ARG TARGETARCH
COPY dist/ /dist/
RUN test -f "/dist/linux-${TARGETARCH}/opendash" && \
    install -d -m 0755 /out && \
    install -m 0755 "/dist/linux-${TARGETARCH}/opendash" /out/opendash && \
    install -d -m 0700 -o 65532 -g 65532 /stage/data

RUN mkdir /docs && for doc in LICENSE NOTICE THIRD_PARTY_NOTICES.txt SOURCE.md; do cp "/dist/linux-${TARGETARCH}/$doc" /docs/ || exit 1; done

FROM gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab
COPY --from=prep /out/opendash /usr/local/bin/opendash
COPY --from=prep --chown=65532:65532 /stage/data /data
COPY --from=prep /docs/ /usr/share/doc/opendash/
USER 65532:65532
WORKDIR /data
VOLUME ["/data"]
EXPOSE 18766
ENV OPENDASH_SITE_ROOT=/data \
    OPENDASH_PORT=18766 \
    OPENDASH_BIND_ADDR=0.0.0.0 \
    OPENDASH_LOG_LEVEL=info
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/opendash", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/opendash"]
CMD ["serve"]
