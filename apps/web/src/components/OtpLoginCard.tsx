"use client";

import React, { useState } from "react";
import type { UserRecord } from "@civic1/contracts/generated/types";
import { formatApiError, getApiClient, saveStoredAuth } from "@/lib/apiClient";
import { useLocalePrefs } from "@/lib/useLocalePrefs";

interface OtpLoginCardProps {
  onSuccess?: (user: UserRecord) => void;
  heading?: string;
}

export function OtpLoginCard({ onSuccess, heading }: OtpLoginCardProps) {
  const { prefs } = useLocalePrefs();
  const [identifier, setIdentifier] = useState("");
  const [channel, setChannel] = useState<"phone_otp" | "email_otp">("email_otp");
  const [displayName, setDisplayName] = useState("");
  const [otpCode, setOtpCode] = useState("");
  const [step, setStep] = useState<"request" | "verify">("request");
  const [devOtp, setDevOtp] = useState<string | null>(null);
  const [expiresIn, setExpiresIn] = useState<number | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);

  const handleRequestOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!identifier.trim()) {
      setError("Please enter a phone number or email address.");
      return;
    }
    setLoading(true);
    setError(null);
    setStatusMsg(null);
    try {
      const client = getApiClient();
      const res = await client.requestOtp({
        identifier: identifier.trim(),
        channel,
      });
      setDevOtp(res.dev_test_otp ?? null);
      setExpiresIn(res.expires_in_seconds);
      setStep("verify");
      setStatusMsg(
        `OTP sent via ${res.channel}. Expires in ${res.expires_in_seconds}s.`,
      );
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  };

  const handleVerifyOtp = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!otpCode.trim()) {
      setError("Please enter the 6-digit OTP code.");
      return;
    }
    setLoading(true);
    setError(null);
    setStatusMsg(null);
    try {
      const client = getApiClient();
      const res = await client.verifyOtp({
        identifier: identifier.trim(),
        code: otpCode.trim(),
        display_name: displayName.trim() || undefined,
        language: prefs.locale,
      });
      saveStoredAuth(res.access_token, res.user);
      setStatusMsg(`Signed in as ${res.user.display_name || res.user.id}.`);
      setOtpCode("");
      setDevOtp(null);
      setStep("request");
      onSuccess?.(res.user);
    } catch (err) {
      setError(formatApiError(err));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="card" aria-labelledby="otp-login-heading">
      <h2 id="otp-login-heading">{heading || "Sign in with OTP"}</h2>
      <p style={{ color: "var(--muted)", marginTop: 0 }}>
        Phone or email OTP only. Civic1 never requires Aadhaar for citizen reporting.
      </p>

      {error && (
        <div className="emergency-alert" role="alert">
          {error}
        </div>
      )}
      {statusMsg && (
        <div className="card card-subtle" role="status">
          {statusMsg}
          {devOtp && (
            <div style={{ marginTop: 6 }}>
              <strong>Dev/Test OTP:</strong>{" "}
              <code data-testid="dev-otp-code">{devOtp}</code>
            </div>
          )}
        </div>
      )}

      {step === "request" ? (
        <form onSubmit={handleRequestOtp} noValidate>
          <div className="grid">
            <div className="field">
              <label htmlFor="otpChannel">OTP Channel</label>
              <select
                id="otpChannel"
                value={channel}
                onChange={(e) => setChannel(e.target.value as "phone_otp" | "email_otp")}
              >
                <option value="email_otp">Email OTP</option>
                <option value="phone_otp">Phone OTP (SMS)</option>
              </select>
            </div>
            <div className="field">
              <label htmlFor="otpIdentifier">
                {channel === "phone_otp" ? "Phone Number" : "Email Address"}
              </label>
              <input
                id="otpIdentifier"
                type={channel === "phone_otp" ? "tel" : "email"}
                value={identifier}
                onChange={(e) => setIdentifier(e.target.value)}
                placeholder={
                  channel === "phone_otp" ? "+919876543210" : "citizen@example.com"
                }
                required
              />
            </div>
          </div>
          <button type="submit" className="btn" disabled={loading}>
            {loading ? "Requesting OTP..." : "Send OTP"}
          </button>
        </form>
      ) : (
        <form onSubmit={handleVerifyOtp} noValidate>
          <div className="grid">
            <div className="field">
              <label htmlFor="otpCode">
                Enter 6-digit OTP {expiresIn ? `(valid ${expiresIn}s)` : ""}
              </label>
              <input
                id="otpCode"
                type="text"
                inputMode="numeric"
                value={otpCode}
                onChange={(e) => setOtpCode(e.target.value)}
                placeholder="6-digit code"
                required
              />
            </div>
            <div className="field">
              <label htmlFor="otpDisplayName">Display Name (optional)</label>
              <input
                id="otpDisplayName"
                type="text"
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="e.g., Asha Citizen"
              />
            </div>
          </div>
          <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
            <button type="submit" className="btn" disabled={loading}>
              {loading ? "Verifying..." : "Verify & Sign In"}
            </button>
            <button
              type="button"
              className="btn secondary"
              onClick={() => {
                setStep("request");
                setError(null);
              }}
            >
              Change Number / Email
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
