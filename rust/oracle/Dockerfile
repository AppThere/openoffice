# The AOO oracle: Apache OpenOffice 4.1.17 running headless, for writing golden files.
#
#     docker build -t rso-oracle rust/oracle
#     docker run --rm -v "$PWD:/repo" -w /repo rso-oracle
#
# The run writes rust/tests/golden/ in the mounted checkout. Fonts are fixed here (DejaVu,
# Liberation, Carlito, Caladea) so later page-image goldens don't depend on the host.
FROM debian:bookworm-slim

RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates curl dpkg python3 \
      libx11-6 libxext6 libsm6 libice6 libxrender1 libxinerama1 libxrandr2 \
      libfreetype6 libfontconfig1 \
      fonts-dejavu-core fonts-liberation fonts-crosextra-carlito fonts-crosextra-caladea \
 && rm -rf /var/lib/apt/lists/*

COPY install_aoo.sh /usr/local/bin/install_aoo.sh
RUN sh /usr/local/bin/install_aoo.sh /opt/aoo

# The big performance-test sheets need up to five minutes each, as in the committed goldens.
ENTRYPOINT ["python3", "rust/oracle/run_oracle.py", "--aoo", "/opt/aoo/opt/openoffice4/program", "--timeout", "300"]
