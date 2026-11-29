# Cloud-Agnostic Staging Topology Specification (WP-E1)
#
# Defines the 5 core infrastructure components required for Civic1 staging:
#   1. api            - Rust Axum HTTP API (port 8080, /v1/health)
#   2. outbox_worker  - Transactional outbox worker (Postgres -> SMTP/FCM)
#   3. postgres       - Managed PostgreSQL 16 + PostGIS 3.4
#   4. object_store   - S3-compatible buckets (private evidence + public redacted)
#   5. clamav         - Internal malware-scanning daemon (TCP 3310)
#
# When Q3 (cloud_target) is decided, bind a provider module (e.g. ./modules/aws
# or ./modules/gcp) to consume `local.staging_topology` and `local.required_secret_contracts`.

locals {
  name_prefix = "civic1-${var.environment}"

  common_tags = {
    project         = "civic1"
    environment     = var.environment
    pilot_geography = var.pilot_geography
    managed_by      = "opentofu"
  }

  staging_topology = {
    cloud_target = var.cloud_target
    region       = var.region

    compute = {
      api = {
        name          = "${local.name_prefix}-api"
        image         = var.container_image_api
        replicas      = var.api_replicas
        port          = 8080
        health_path   = "/v1/health"
        public_access = true
        env = {
          CIVIC1_ENV                 = var.environment
          PILOT_GEOGRAPHY            = var.pilot_geography
          S3_BUCKET_PRIVATE_EVIDENCE = var.s3_bucket_private_evidence
          S3_BUCKET_PUBLIC_REDACTED  = var.s3_bucket_public_redacted
          CLAMAV_PORT                = "3310"
          AI_PROVIDER                = "deterministic_only"
        }
        secret_refs = [
          "database_url",
          "jwt_signing_key",
          "s3_access_key_id",
          "s3_secret_access_key",
          "otp_provider_api_key",
        ]
      }

      outbox_worker = {
        name          = "${local.name_prefix}-outbox-worker"
        image         = var.container_image_worker
        replicas      = 1
        public_access = false
        env = {
          CIVIC1_ENV                 = var.environment
          PILOT_GEOGRAPHY            = var.pilot_geography
          S3_BUCKET_PRIVATE_EVIDENCE = var.s3_bucket_private_evidence
          S3_BUCKET_PUBLIC_REDACTED  = var.s3_bucket_public_redacted
        }
        secret_refs = [
          "database_url",
          "s3_access_key_id",
          "s3_secret_access_key",
          "smtp_password",
          "fcm_service_account_json",
        ]
      }

      clamav = {
        name          = "${local.name_prefix}-clamav"
        image         = "clamav/clamav:stable"
        replicas      = 1
        port          = 3310
        public_access = false
      }
    }

    postgres_postgis = {
      name                    = "${local.name_prefix}-pg"
      engine                  = "postgres"
      engine_version          = var.postgres_version
      postgis_version         = var.postgis_version
      tls_required            = true
      public_access           = false
      automated_backups       = true
      backup_retention_days   = 7
      point_in_time_recovery  = true
    }

    object_store = {
      private_evidence_bucket = {
        name                = var.s3_bucket_private_evidence
        block_public_access = true
        versioning          = true
        encryption          = "AES256"
      }
      public_redacted_bucket = {
        name                = var.s3_bucket_public_redacted
        block_public_access = false
        versioning          = true
        encryption          = "AES256"
      }
    }
  }
}

resource "terraform_data" "staging_topology_manifest" {
  input = local.staging_topology
}
