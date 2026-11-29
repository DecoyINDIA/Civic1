variable "environment" {
  description = "Deployment environment name."
  type        = string
  default     = "staging"

  validation {
    condition     = contains(["staging", "pilot"], var.environment)
    error_message = "environment must be 'staging' or 'pilot'."
  }
}

variable "pilot_geography" {
  description = "Verified pilot geography scope (Bhubaneswar, Odisha only)."
  type        = string
  default     = "bhubaneswar_odisha"

  validation {
    condition     = var.pilot_geography == "bhubaneswar_odisha"
    error_message = "Only bhubaneswar_odisha is verified for the pilot."
  }
}

variable "cloud_target" {
  description = "Q3 cloud target decision. Set to 'undecided' until owner selects a provider."
  type        = string
  default     = "undecided"

  validation {
    condition = contains(
      ["undecided", "aws", "gcp", "azure", "hetzner", "digitalocean", "on_prem_k8s"],
      var.cloud_target
    )
    error_message = "cloud_target must be one of: undecided, aws, gcp, azure, hetzner, digitalocean, on_prem_k8s."
  }
}

variable "region" {
  description = "Target cloud region (India data-residency region recommended for DPDP)."
  type        = string
  default     = "ap-south-1"
}

variable "container_image_api" {
  description = "Immutable container image reference (digest or tag) for civic1-api."
  type        = string
  default     = "ghcr.io/civic1/civic1-api:staging"
}

variable "container_image_worker" {
  description = "Immutable container image reference for civic1-outbox-worker."
  type        = string
  default     = "ghcr.io/civic1/civic1-outbox-worker:staging"
}

variable "api_replicas" {
  description = "Desired replica count for civic1-api."
  type        = number
  default     = 1

  validation {
    condition     = var.api_replicas >= 1 && var.api_replicas <= 10
    error_message = "api_replicas must be between 1 and 10 for staging."
  }
}

variable "postgres_version" {
  description = "PostgreSQL major version."
  type        = string
  default     = "16"
}

variable "postgis_version" {
  description = "PostGIS version."
  type        = string
  default     = "3.4"
}

variable "s3_bucket_private_evidence" {
  description = "Private S3-compatible bucket for raw/quarantined citizen evidence."
  type        = string
  default     = "civic1-staging-evidence-private"
}

variable "s3_bucket_public_redacted" {
  description = "S3-compatible bucket for EXIF-stripped/redacted public evidence."
  type        = string
  default     = "civic1-staging-evidence-public"
}
