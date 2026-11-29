"""Geospatial & Infrastructure-Ownership Jurisdiction Resolution Engine (CIVIC1-MASTER-001 Section 22)."""
from __future__ import annotations
import json
import math
from pathlib import Path
from typing import Any, Dict, List, Optional

DATA_DIR = Path(__file__).resolve().parents[2] / "datasets"


def haversine_meters(lat1: float, lon1: float, lat2: float, lon2: float) -> float:
    r = 6371000.0
    p1, p2 = math.radians(lat1), math.radians(lat2)
    dp = math.radians(lat2 - lat1)
    dl = math.radians(lon2 - lon1)
    a = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 2 * r * math.asin(math.sqrt(a))


def point_to_segment_meters(lat: float, lon: float, a: List[float], b: List[float]) -> float:
    # Local planar projection approximation valid at city scale
    cos_lat = math.cos(math.radians(lat))
    ax, ay = a[1] * cos_lat, a[0]
    bx, by = b[1] * cos_lat, b[0]
    px, py = lon * cos_lat, lat
    dx, dy = bx - ax, by - ay
    if dx == 0 and dy == 0:
        return haversine_meters(lat, lon, a[0], a[1])
    t = max(0.0, min(1.0, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
    proj_lon = (ax + t * dx) / cos_lat
    proj_lat = ay + t * dy
    return haversine_meters(lat, lon, proj_lat, proj_lon)


def min_distance_to_polyline(lat: float, lon: float, waypoints: List[List[float]]) -> float:
    if len(waypoints) == 1:
        return haversine_meters(lat, lon, waypoints[0][0], waypoints[0][1])
    return min(
        point_to_segment_meters(lat, lon, waypoints[i], waypoints[i + 1])
        for i in range(len(waypoints) - 1)
    )


class JurisdictionResolutionEngine:
    def __init__(self, authorities_path: Path | None = None, jurisdictions_path: Path | None = None):
        a_path = authorities_path or (DATA_DIR / "authorities" / "bhubaneswar_odisha_authorities.json")
        j_path = jurisdictions_path or (DATA_DIR / "jurisdictions" / "bhubaneswar_zones.json")
        self.authorities = {a["id"]: a for a in json.loads(a_path.read_text(encoding="utf-8"))["authorities"]}
        self.jurisdictions = json.loads(j_path.read_text(encoding="utf-8"))

    def _in_bbox(self, lat: float, lon: float, bbox: Dict[str, float]) -> bool:
        return bbox["min_lat"] <= lat <= bbox["max_lat"] and bbox["min_lon"] <= lon <= bbox["max_lon"]

    def resolve(
        self,
        *,
        latitude: float,
        longitude: float,
        category_id: str,
        subcategory_id: str,
        description: str = "",
        address_hint: str = "",
    ) -> Dict[str, Any]:
        combined_text = f"{description} {address_hint}".lower()
        in_bmc = self._in_bbox(latitude, longitude, self.jurisdictions["bmc_bounding_box"])
        in_odisha = self._in_bbox(latitude, longitude, self.jurisdictions["odisha_bounding_box"])

        # Nationwide category-specific authorities first (Railways, Consumer)
        if subcategory_id == "railway_grievances" or any(k in combined_text for k in ["train", "pnr", "railway", "railmadad"]):
            return self._result("IN-NAT-RAILMADAD", 0.94, [], in_pilot=True, note="Matched Indian Railways jurisdiction (RailMadad).")

        if category_id == "consumer_utilities":
            return self._result("IN-NAT-NCH", 0.90, ["IN-NAT-CPGRAMS"], in_pilot=True, note="Matched National Consumer Helpline (INGRAM).")

        if not in_odisha:
            return {
                "primary_authority": self.authorities["IN-NAT-CPGRAMS"],
                "candidate_authorities": [self.authorities["IN-NAT-CPGRAMS"]],
                "jurisdiction_confidence": 0.40,
                "in_pilot_coverage": False,
                "uncertainty_disclosure": "Location is outside the verified Bhubaneswar/Odisha pilot coverage. Civic1 provides CPGRAMS assisted guidance for Central subjects only; local municipal routing is not yet verified for this region.",
                "requires_clarification": True,
            }

        # Road ownership disambiguation (NH-16 vs Odisha PWD vs BMC)
        if category_id == "roads_transport_infra":
            nh_corridor = self.jurisdictions["special_corridors"][0]
            pwd_corridor = self.jurisdictions["special_corridors"][1]
            nh_dist = min_distance_to_polyline(latitude, longitude, nh_corridor["polyline_waypoints"])
            pwd_dist = min_distance_to_polyline(latitude, longitude, pwd_corridor["polyline_waypoints"])

            nh_kw = any(k in combined_text for k in nh_corridor["keywords"])
            pwd_kw = any(k in combined_text for k in pwd_corridor["keywords"])

            if nh_kw or nh_dist <= nh_corridor["corridor_buffer_meters"]:
                return self._result(
                    "IN-NAT-NHAI",
                    0.93 if nh_kw else 0.86,
                    ["IN-OD-BBSR-BMC", "IN-OD-WORKS-PWD"],
                    in_pilot=True,
                    note="Located on/near National Highway 16 corridor (NHAI jurisdiction). Service lanes may require BMC/PWD confirmation.",
                )
            if pwd_kw or (in_bmc and pwd_dist <= pwd_corridor["corridor_buffer_meters"]):
                return self._result(
                    "IN-OD-WORKS-PWD",
                    0.90 if pwd_kw else 0.78,
                    ["IN-OD-BBSR-BMC"],
                    in_pilot=True,
                    note="Matched Odisha Works Department (PWD) major arterial road in Bhubaneswar.",
                )
            if in_bmc:
                return self._result(
                    "IN-OD-BBSR-BMC",
                    0.88,
                    ["IN-OD-WORKS-PWD"],
                    in_pilot=True,
                    note="Within BMC municipal limits and outside NH-16/PWD arterial buffers; routed to Bhubaneswar Municipal Corporation.",
                )
            return self._result(
                "IN-OD-JANASUNANI",
                0.70,
                ["IN-OD-WORKS-PWD"],
                in_pilot=False,
                note="Outside BMC municipal boundary in Odisha; routed to Odisha Jana Sunani umbrella portal.",
            )

        # Electricity in Central Odisha / Bhubaneswar -> TPCODL
        if category_id == "electricity":
            return self._result(
                "IN-OD-CENT-TPCODL",
                0.95,
                ["IN-OD-JANASUNANI"],
                in_pilot=in_bmc,
                note="Central Odisha electricity distribution license area (TPCODL).",
            )

        # Water supply vs municipal drainage
        if category_id == "water_sanitation":
            if subcategory_id in {"drainage_problems", "sanitation_failures"} and in_bmc:
                return self._result("IN-OD-BBSR-BMC", 0.91, ["IN-OD-BBSR-WATCO"], in_pilot=True, note="Urban stormwater drainage/sanitation inside BMC limits.")
            if in_bmc:
                return self._result("IN-OD-BBSR-WATCO", 0.94, ["IN-OD-BBSR-BMC"], in_pilot=True, note="Piped drinking water & leakage inside Bhubaneswar (WATCO).")
            return self._result("IN-OD-JANASUNANI", 0.72, [], in_pilot=False, note="Outside Bhubaneswar WATCO pilot boundary; routed via Odisha Jana Sunani.")

        # Municipal services (BMC vs BDA parks/encroachment)
        if category_id == "municipal_services":
            if "bda" in combined_text or "encroachment" in combined_text:
                return self._result("IN-OD-BBSR-BDA", 0.87, ["IN-OD-BBSR-BMC"], in_pilot=in_bmc, note="Matched Bhubaneswar Development Authority (BDA) planning/enforcement scope.")
            if in_bmc:
                return self._result("IN-OD-BBSR-BMC", 0.94, ["IN-OD-BBSR-BDA"], in_pilot=True, note="Matched Bhubaneswar Municipal Corporation (BMC) municipal service limits.")
            return self._result("IN-OD-JANASUNANI", 0.72, [], in_pilot=False, note="Outside BMC limits; routed via Odisha Jana Sunani.")

        # State administration, healthcare, education, environment -> Odisha Jana Sunani
        if category_id in {"government_administration", "healthcare", "education", "environment"}:
            return self._result(
                "IN-OD-JANASUNANI",
                0.85,
                ["IN-NAT-CPGRAMS"],
                in_pilot=in_bmc,
                note="State-level service grievance routed to Odisha Jana Sunani (with CPGRAMS fallback for Central schemes).",
            )

        # Fallback / uncertain
        return self._result(
            "IN-OD-JANASUNANI",
            0.55,
            ["IN-OD-BBSR-BMC", "IN-NAT-CPGRAMS"],
            in_pilot=in_bmc,
            note="Uncertain jurisdiction; presenting candidate authorities for citizen confirmation or manual review.",
            requires_clarification=True,
        )

    def _result(
        self,
        primary_id: str,
        confidence: float,
        alt_ids: List[str],
        *,
        in_pilot: bool,
        note: str,
        requires_clarification: bool = False,
    ) -> Dict[str, Any]:
        primary = self.authorities[primary_id]
        candidates = [primary] + [self.authorities[aid] for aid in alt_ids if aid in self.authorities]
        return {
            "primary_authority": primary,
            "candidate_authorities": candidates,
            "jurisdiction_confidence": round(confidence, 3),
            "in_pilot_coverage": in_pilot,
            "uncertainty_disclosure": note,
            "requires_clarification": requires_clarification or confidence < 0.70,
        }
