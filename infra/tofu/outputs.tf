output "staging_topology" {
  description = "Cloud-agnostic staging topology contract for provider binding."
  value       = terraform_data.staging_topology_manifest.output
}

output "required_secret_paths" {
  description = "Secret manager paths that must be populated out-of-band before deploy."
  value = {
    for k, v in local.required_secret_contracts : k => {
      secret_path = v.secret_path
      env_var     = v.env_var
      consumers   = v.consumers
    }
  }
}

output "q3_cloud_target_status" {
  description = "Indicates whether Q3 cloud target has been selected."
  value       = var.cloud_target == "undecided" ? "BLOCKED_ON_Q3_DECISION" : "READY:${var.cloud_target}"
}
