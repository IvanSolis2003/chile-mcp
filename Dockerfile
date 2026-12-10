FROM rust:1.100.1-trixie AS compilacion
WORKDIR /codigo
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY data data
RUN cargo build --release --locked -p chile-server

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 chile \
    && install -d -o chile /datos
COPY --from=compilacion /codigo/target/release/chile-server /usr/local/bin/chile-server
USER chile
ENV CHILE_MCP_DIRECCION=0.0.0.0:8080 CHILE_MCP_DB=/datos/chile-mcp.sqlite
VOLUME /datos
EXPOSE 8080
ENTRYPOINT ["chile-server"]
CMD ["http"]
