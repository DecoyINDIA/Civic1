import http from 'k6/http';
import { check, sleep } from 'k6';
import { Trend } from 'k6/metrics';

// Non-AI endpoint latency trends (ms)
const healthDuration = new Trend('civic1_health_duration', true);
const publicIssuesDuration = new Trend('civic1_public_issues_duration', true);
const authoritiesDuration = new Trend('civic1_authorities_duration', true);
const classifyDuration = new Trend('civic1_classify_duration', true);
const resolveDuration = new Trend('civic1_jurisdictions_resolve_duration', true);

export const options = {
  stages: [
    { duration: '10s', target: 10 },
    { duration: '30s', target: 20 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    http_req_failed: ['rate<0.01'],
    http_req_duration: ['p(95)<500'],
    civic1_health_duration: ['p(95)<500'],
    civic1_public_issues_duration: ['p(95)<500'],
    civic1_authorities_duration: ['p(95)<500'],
    civic1_classify_duration: ['p(95)<500'],
    civic1_jurisdictions_resolve_duration: ['p(95)<500'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://127.0.0.1:8080';
const JSON_HEADERS = { 'Content-Type': 'application/json' };

const CLASSIFY_PAYLOAD = JSON.stringify({
  description: 'Large pothole and broken streetlight near Saheed Nagar Janpath',
});

const RESOLVE_PAYLOAD = JSON.stringify({
  latitude: 20.289,
  longitude: 85.847,
  category_id: 'roads_transport_infra',
  subcategory_id: 'potholes',
  description: 'Pothole near Saheed Nagar',
  address_hint: 'Saheed Nagar, Bhubaneswar',
});

export default function () {
  // 1. GET /v1/health
  const rHealth = http.get(`${BASE_URL}/v1/health`);
  healthDuration.add(rHealth.timings.duration);
  check(rHealth, { 'health 200': (r) => r.status === 200 });

  // 2. GET /v1/public/issues (canonical route in backend/api/src/routes/mod.rs)
  const rIssues = http.get(`${BASE_URL}/v1/public/issues`);
  publicIssuesDuration.add(rIssues.timings.duration);
  check(rIssues, { 'public issues 200': (r) => r.status === 200 });

  // 3. GET /v1/authorities
  const rAuth = http.get(`${BASE_URL}/v1/authorities`);
  authoritiesDuration.add(rAuth.timings.duration);
  check(rAuth, { 'authorities 200': (r) => r.status === 200 });

  // 4. POST /v1/classify
  const rClassify = http.post(`${BASE_URL}/v1/classify`, CLASSIFY_PAYLOAD, {
    headers: JSON_HEADERS,
  });
  classifyDuration.add(rClassify.timings.duration);
  check(rClassify, { 'classify 200': (r) => r.status === 200 });

  // 5. POST /v1/jurisdictions/resolve (canonical routing endpoint in backend/api/src/routes/mod.rs)
  const rResolve = http.post(`${BASE_URL}/v1/jurisdictions/resolve`, RESOLVE_PAYLOAD, {
    headers: JSON_HEADERS,
  });
  resolveDuration.add(rResolve.timings.duration);
  check(rResolve, { 'jurisdictions resolve 200': (r) => r.status === 200 });

  sleep(0.1);
}
