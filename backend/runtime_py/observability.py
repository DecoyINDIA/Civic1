"""Prometheus-format metrics collector and daily AI budget guardrail (Sections 20 & 55). Never logs sensitive grievance bodies."""
from __future__ import annotations
from dataclasses import dataclass, field
from typing import Dict


@dataclass
class ObservabilityRegistry:
    ai_daily_budget_usd: float = 25.0
    ai_spend_today_usd: float = 0.0
    counters: Dict[str, int] = field(default_factory=lambda: {
        "http_requests_total": 0,
        "http_errors_total": 0,
        "auth_failures_total": 0,
        "submission_failures_total": 0,
        "ai_budget_fallbacks_total": 0,
    })

    def inc(self, metric: str, value: int = 1):
        self.counters[metric] = self.counters.get(metric, 0) + value

    def can_use_external_ai(self, estimated_cost_usd: float) -> bool:
        if self.ai_spend_today_usd + estimated_cost_usd > self.ai_daily_budget_usd:
            self.inc("ai_budget_fallbacks_total")
            return False
        self.ai_spend_today_usd += estimated_cost_usd
        return True

    def render_prometheus(self) -> str:
        lines = [f"# Civic1 Observability Metrics (Zero PII)"]
        for k, v in sorted(self.counters.items()):
            lines.append(f"civic1_{k} {v}")
        lines.append(f"civic1_ai_spend_today_usd {self.ai_spend_today_usd:.4f}")
        lines.append(f"civic1_ai_daily_budget_usd {self.ai_daily_budget_usd:.4f}")
        return "\n".join(lines) + "\n"
