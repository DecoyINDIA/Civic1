# Secret Manager Contract (Zero Secrets in Repo or State)
#
# Actual secret values MUST be populated out-of-band in the chosen Q3 cloud
# secret manager (e.g., AWS Secrets Manager, GCP Secret Manager, Azure Key Vault,
# or Kubernetes External Secrets) and referenced by key name at container runtime.

locals {
  secret_prefix = "civic1/${var.environment}"

  required_secret_contracts = {
    database_url = {
      secret_path = "${local.secret_prefix}/database-url"
      env_var     = "DATABASE_URL"
      description = "PostgreSQL+PostGIS connection URI with TLS enabled."
      consumers   = ["api", "outbox_worker"]
    }
    jwt_signing_key = {
      secret_path = "${local.secret_prefix}/jwt-signing-key"
      env_var     = "JWT_SIGNING_KEY"
      description = "HMAC/EdDSA signing key (>=32 bytes) for citizen/admin JWTs."
      consumers   = ["api"]
    }
    s3_access_key_id = {
      secret_path = "${local.secret_prefix}/s3-access-key-id"
      env_var     = "S3_ACCESS_KEY_ID"
      description = "Least-privilege object store access key."
      consumers   = ["api", "outbox_worker"]
    }
    s3_secret_access_key = {
      secret_path = "${local.secret_prefix}/s3-secret-access-key"
      env_var     = "S3_SECRET_ACCESS_KEY"
      description = "Least-privilege object store secret key."
      consumers   = ["api", "outbox_worker"]
    }
    otp_provider_api_key = {
      secret_path = "${local.secret_prefix}/otp-provider-api-key"
      env_var     = "OTP_PROVIDER_API_KEY"
      description = "DLT-registered SMS/OTP provider credential (Q5)."
      consumers   = ["api"]
    }
    smtp_password = {
      secret_path = "${local.secret_prefix}/smtp-password"
      env_var     = "SMTP_PASSWORD"
      description = "Official Level-B grievance email relay credential."
      consumers   = ["outbox_worker"]
    }
    fcm_service_account_json = {
      secret_path = "${local.secret_prefix}/fcm-service-account-json"
      env_var     = "FCM_SERVICE_ACCOUNT_JSON"
      description = "Firebase Cloud Messaging service account JSON for push updates."
      consumers   = ["outbox_worker"]
    }
  }
}

resource "terraform_data" "secret_contract" {
  for_each = local.required_secret_contracts

  input = {
    secret_path = each.value.secret_path
    env_var     = each.value.env_var
    consumers   = each.value.consumers
  }
}
