FROM ubuntu:24.04

RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential ca-certificates curl git python3 \
    && rm -rf /var/lib/apt/lists/* \
    && (id ubuntu >/dev/null 2>&1 || useradd --create-home --user-group --shell /bin/bash ubuntu) \
    && install -d -o ubuntu -g ubuntu /home/ubuntu/.cargo

ENV RUSTUP_HOME=/opt/rustup
RUN curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs -o /tmp/rustup.sh \
    && CARGO_HOME=/opt/cargo sh /tmp/rustup.sh -y --profile minimal --default-toolchain stable --no-modify-path \
    && rm /tmp/rustup.sh

ENV PATH="/opt/cargo/bin:${PATH}"
ENV HOME=/home/ubuntu
USER ubuntu
WORKDIR /workspace
CMD ["bash"]
