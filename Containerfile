FROM docker.io/library/rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p dms-server

FROM docker.io/library/debian:bookworm-slim
COPY --from=build /src/target/release/dms-server /usr/local/bin/dms-server
ENV STORAGE_DIR=/var/lib/dms/storage
EXPOSE 3000
CMD ["dms-server"]
