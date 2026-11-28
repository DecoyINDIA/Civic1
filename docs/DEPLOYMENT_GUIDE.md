# Deployment Guide

1. Push repository to `https://github.com/DecoyINDIA/Civic1` (`main`).
2. Start local Postgres/PostGIS + MinIO via `docker compose -f infrastructure/docker-compose.yml up -d`.
3. Run `python3 -m unittest discover -s tests -p 'test_*.py' -v` or `cargo test --workspace`.
4. Configure `.env` from `.env.example` with managed secrets before staging deployment.
