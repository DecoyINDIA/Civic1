terraform {
  required_version = ">= 1.6.0"

  # Remote state backend is intentionally unconfigured until Q3 (cloud target)
  # is selected by the project owner. Pass `-backend-config=...` at deploy time.
}
