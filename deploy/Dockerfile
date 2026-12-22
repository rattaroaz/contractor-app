FROM rust:1.95-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p ca-server

FROM debian:bookworm-slim
RUN useradd --system --home /var/lib/ca-server --create-home ca-server
COPY --from=build /src/target/release/ca-server /usr/local/bin/ca-server
USER ca-server
WORKDIR /var/lib/ca-server
EXPOSE 8742
ENTRYPOINT ["/usr/local/bin/ca-server"]
CMD ["serve"]
