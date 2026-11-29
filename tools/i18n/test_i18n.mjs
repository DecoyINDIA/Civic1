import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  buildExpectedOutputs,
  escapeAndroidXml,
  loadAndValidateBundles,
} from "./generate.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, "../..");

// 1. Key parity & pilot-only validation
const bundles = loadAndValidateBundles();
assert.deepEqual(Object.keys(bundles), ["en", "hi", "or"]);

// 2. Candidate locales are parked under _candidates/
for (const candidate of ["bn", "mr", "ta", "te"]) {
  assert.ok(
    fs.existsSync(path.join(ROOT, `packages/localization/_candidates/${candidate}.json`)),
    `Candidate locale ${candidate}.json must be parked under _candidates/`
  );
  assert.ok(
    !fs.existsSync(path.join(ROOT, `packages/localization/${candidate}.json`)),
    `Candidate locale ${candidate}.json must not sit in packages/localization/`
  );
}

// 3. Android XML escaping
assert.equal(escapeAndroidXml("Confirm & Submit"), "Confirm &amp; Submit");
assert.equal(escapeAndroidXml("Don't <click> \"here\""), "Don\\'t &lt;click&gt; \\\"here\\\"");

// 4. Deterministic / idempotent generation matches disk
const first = buildExpectedOutputs(bundles);
const second = buildExpectedOutputs(bundles);
assert.equal(first.size, 4);
for (const [relPath, expected] of first.entries()) {
  assert.equal(second.get(relPath), expected, `Non-deterministic output for ${relPath}`);
  const actual = fs.readFileSync(path.join(ROOT, relPath), "utf8").replace(/\r\n/g, "\n");
  assert.equal(actual, expected, `Disk output drifted for ${relPath}`);
}

console.log("I18N_GENERATOR_AND_PARITY_TESTS_PASSED=true");
