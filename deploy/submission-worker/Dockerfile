FROM ubuntu:24.04
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 libstdc++6 \
    && rm -rf /var/lib/apt/lists/* \
    && mkdir -p /submission /usr/local/libexec
COPY launch.py /usr/local/libexec/pokerbots-launch.py
