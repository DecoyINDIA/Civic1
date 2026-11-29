#!/usr/bin/env node
/**
 * Deterministic contract codegen from packages/contracts/openapi.yaml.
 * Generates:
 *   - packages/contracts/generated/types.ts
 *   - packages/contracts/generated/client.ts
 *   - apps/android/app/src/main/java/in/xolver/civic1/data/remote/ApiModels.kt
 *
 * Usage:
 *   node packages/contracts/generate.mjs          # write generated files
 *   node packages/contracts/generate.mjs --check  # verify parity without writing
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../..");
const specPath = path.join(__dirname, "openapi.yaml");
const tsTypesPath = path.join(__dirname, "generated", "types.ts");
const tsClientPath = path.join(__dirname, "generated", "client.ts");
const kotlinModelsPath = path.join(
  repoRoot,
  "apps/android/app/src/main/java/in/xolver/civic1/data/remote/ApiModels.kt",
);

const checkOnly = process.argv.includes("--check");

function parseScalar(raw) {
  const s = raw.trim();
  if (s === "true") return true;
  if (s === "false") return false;
  if (s === "null" || s === "~") return null;
  if (s === "[]") return [];
  if (s === "{}") return {};
  if ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'"))) {
    return s.slice(1, -1);
  }
  if (/^-?\d+(\.\d+)?$/.test(s)) return Number(s);
  return s;
}

/**
 * Minimal indentation-based YAML parser sufficient for OpenAPI 3.1 specs.
 */
function parseYaml(text) {
  const rawLines = text.split(/\r?\n/);
  const lines = [];
  for (let i = 0; i < rawLines.length; i++) {
    const line = rawLines[i];
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const indent = line.length - line.trimStart().length;
    lines.push({ indent, text: trimmed, lineNo: i + 1 });
  }

  let idx = 0;

  function parseBlock(minIndent) {
    if (idx >= lines.length) return {};
    if (lines[idx].text.startsWith("- ")) {
      return parseList(minIndent);
    }
    return parseMap(minIndent);
  }

  function parseList(minIndent) {
    const arr = [];
    while (idx < lines.length && lines[idx].indent >= minIndent && lines[idx].text.startsWith("- ")) {
      const itemIndent = lines[idx].indent;
      const rest = lines[idx].text.slice(2).trim();
      idx++;
      if (!rest) {
        if (idx < lines.length && lines[idx].indent > itemIndent) {
          arr.push(parseBlock(lines[idx].indent));
        } else {
          arr.push(null);
        }
      } else if (rest.includes(": ") || rest.endsWith(":")) {
        const obj = {};
        const colon = rest.indexOf(":");
        const k = parseScalar(rest.slice(0, colon));
        const vRaw = rest.slice(colon + 1).trim();
        if (vRaw === ">" || vRaw === "|") {
          obj[k] = parseFoldedScalar(itemIndent + 2);
        } else if (vRaw === "") {
          if (idx < lines.length && lines[idx].indent > itemIndent) {
            obj[k] = parseBlock(lines[idx].indent);
          } else {
            obj[k] = {};
          }
        } else {
          obj[k] = parseScalar(vRaw);
        }
        while (idx < lines.length && lines[idx].indent > itemIndent && !lines[idx].text.startsWith("- ")) {
          const subColon = lines[idx].text.indexOf(":");
          if (subColon === -1) break;
          const sk = parseScalar(lines[idx].text.slice(0, subColon));
          const svRaw = lines[idx].text.slice(subColon + 1).trim();
          const curIndent = lines[idx].indent;
          idx++;
          if (svRaw === ">" || svRaw === "|") {
            obj[sk] = parseFoldedScalar(curIndent);
          } else if (svRaw === "") {
            if (idx < lines.length && lines[idx].indent > curIndent) {
              obj[sk] = parseBlock(lines[idx].indent);
            } else {
              obj[sk] = {};
            }
          } else {
            obj[sk] = parseScalar(svRaw);
          }
        }
        arr.push(obj);
      } else {
        arr.push(parseScalar(rest));
      }
    }
    return arr;
  }

  function parseFoldedScalar(parentIndent) {
    const parts = [];
    while (idx < lines.length && lines[idx].indent > parentIndent) {
      parts.push(lines[idx].text);
      idx++;
    }
    return parts.join(" ");
  }

  function parseMap(minIndent) {
    const obj = {};
    while (idx < lines.length && lines[idx].indent >= minIndent) {
      if (lines[idx].text.startsWith("- ")) break;
      const curIndent = lines[idx].indent;
      const text = lines[idx].text;
      const colon = text.indexOf(":");
      if (colon === -1) {
        idx++;
        continue;
      }
      const key = String(parseScalar(text.slice(0, colon)));
      const valRaw = text.slice(colon + 1).trim();
      idx++;
      if (valRaw === ">" || valRaw === "|") {
        obj[key] = parseFoldedScalar(curIndent);
      } else if (valRaw === "") {
        if (idx < lines.length && lines[idx].indent > curIndent) {
          obj[key] = parseBlock(lines[idx].indent);
        } else {
          obj[key] = {};
        }
      } else {
        obj[key] = parseScalar(valRaw);
      }
    }
    return obj;
  }

  return parseBlock(0);
}

function refName(ref) {
  return ref.split("/").pop();
}

function tsTypeForSchema(schema) {
  if (!schema) return "unknown";
  if (schema.$ref) return refName(schema.$ref);
  if (Array.isArray(schema.enum)) {
    return schema.enum.map((v) => JSON.stringify(v)).join(" | ");
  }
  switch (schema.type) {
    case "string":
      return "string";
    case "integer":
    case "number":
      return "number";
    case "boolean":
      return "boolean";
    case "array":
      return `${tsTypeForSchema(schema.items)}[]`;
    case "object":
      return "Record<string, unknown>";
    default:
      return "unknown";
  }
}

function generateTsTypes(spec) {
  const schemas = spec.components?.schemas ?? {};
  const lines = [
    "// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.",
    "// Run `node packages/contracts/generate.mjs` to regenerate.",
    "",
  ];

  for (const [name, schema] of Object.entries(schemas)) {
    if (Array.isArray(schema.enum)) {
      lines.push(`export type ${name} = ${schema.enum.map((v) => JSON.stringify(v)).join(" | ")};`);
      lines.push("");
      continue;
    }
    if (schema.type === "object" || schema.properties) {
      const req = new Set(Array.isArray(schema.required) ? schema.required : []);
      lines.push(`export interface ${name} {`);
      for (const [prop, propSchema] of Object.entries(schema.properties ?? {})) {
        const optional = req.has(prop) ? "" : "?";
        const nullable = propSchema.nullable ? " | null" : "";
        lines.push(`  ${prop}${optional}: ${tsTypeForSchema(propSchema)}${nullable};`);
      }
      lines.push("}");
      lines.push("");
    } else {
      lines.push(`export type ${name} = ${tsTypeForSchema(schema)};`);
      lines.push("");
    }
  }

  lines.push("export interface ApiPaths {");
  for (const [p, ops] of Object.entries(spec.paths ?? {})) {
    lines.push(`  ${JSON.stringify(p)}: {`);
    for (const [method, op] of Object.entries(ops)) {
      const okCode = Object.keys(op.responses ?? {}).find((c) => c.startsWith("2")) ?? "200";
      const respSchema = op.responses?.[okCode]?.content?.["application/json"]?.schema;
      const reqSchema = op.requestBody?.content?.["application/json"]?.schema;
      lines.push(`    ${method}: {`);
      lines.push(`      operationId: ${JSON.stringify(op.operationId ?? `${method}_${p}`)};`);
      lines.push(`      request: ${reqSchema ? tsTypeForSchema(reqSchema) : "never"};`);
      lines.push(`      response: ${respSchema ? tsTypeForSchema(respSchema) : "Record<string, unknown>"};`);
      lines.push("    };");
    }
    lines.push("  };");
  }
  lines.push("}");
  lines.push("");

  return lines.join("\n");
}

function generateTsClient(spec) {
  const schemas = spec.components?.schemas ?? {};
  const usedTypes = new Set();
  const methods = [];

  for (const [p, ops] of Object.entries(spec.paths ?? {})) {
    for (const [method, op] of Object.entries(ops)) {
      const opId = op.operationId;
      if (!opId) continue;
      const params = Array.isArray(op.parameters) ? op.parameters : [];
      const pathParams = params.filter((pr) => pr.in === "path");
      const queryParams = params.filter((pr) => pr.in === "query");
      const headerParams = params.filter((pr) => pr.in === "header");
      const reqSchema = op.requestBody?.content?.["application/json"]?.schema;
      const reqRequired = Boolean(op.requestBody?.required);
      const okCode = Object.keys(op.responses ?? {}).find((c) => c.startsWith("2")) ?? "200";
      const respSchema = op.responses?.[okCode]?.content?.["application/json"]?.schema;

      const reqType = reqSchema ? tsTypeForSchema(reqSchema) : null;
      const respType = respSchema ? tsTypeForSchema(respSchema) : "Record<string, unknown>";
      if (reqSchema?.$ref) usedTypes.add(refName(reqSchema.$ref));
      if (respSchema?.$ref) usedTypes.add(refName(respSchema.$ref));

      const requiredArgs = [];
      const optionalArgs = [];
      for (const pp of pathParams) {
        requiredArgs.push(`${pp.name}: string`);
      }
      if (reqType) {
        if (reqRequired) {
          requiredArgs.push(`body: ${reqType}`);
        } else {
          optionalArgs.push(`body?: ${reqType}`);
        }
      }
      if (queryParams.length > 0) {
        const qFields = queryParams
          .map((qp) => `${qp.name}${qp.required ? "" : "?"}: ${tsTypeForSchema(qp.schema)}`)
          .join("; ");
        const allQOpt = queryParams.every((qp) => !qp.required);
        if (allQOpt) {
          optionalArgs.push(`query?: { ${qFields} }`);
        } else {
          requiredArgs.push(`query: { ${qFields} }`);
        }
      }
      if (headerParams.length > 0) {
        const hFields = headerParams
          .map((hp) => `${JSON.stringify(hp.name)}${hp.required ? "" : "?"}: string`)
          .join("; ");
        const allOpt = headerParams.every((hp) => !hp.required);
        if (allOpt) {
          optionalArgs.push(`headers?: { ${hFields} }`);
        } else {
          requiredArgs.push(`headers: { ${hFields} }`);
        }
      }
      const args = [...requiredArgs, ...optionalArgs];

      const urlExpr = "`/v1" + p.replace(/\{([^}]+)\}/g, "${encodeURIComponent($1)}") + "`";
      const bodyLines = [];
      let finalPathExpr = urlExpr;
      if (queryParams.length > 0) {
        bodyLines.push("    const qs = new URLSearchParams();");
        for (const qp of queryParams) {
          bodyLines.push(`    if (query?.${qp.name} !== undefined) qs.set(${JSON.stringify(qp.name)}, String(query.${qp.name}));`);
        }
        bodyLines.push("    const qStr = qs.toString();");
        finalPathExpr = `\`\${${urlExpr}}\${qStr ? \`?\${qStr}\` : ""}\``;
      }

      const initParts = [`method: ${JSON.stringify(method.toUpperCase())}`];
      if (headerParams.length > 0) {
        initParts.push("headers: headers as Record<string, string>");
      }
      if (reqType) {
        initParts.push(reqRequired ? "body: JSON.stringify(body)" : "body: JSON.stringify(body ?? {})");
      }

      bodyLines.push(`    return this.request<${respType}>(${finalPathExpr}, { ${initParts.join(", ")} });`);

      methods.push(`  ${opId}(${args.join(", ")}): Promise<${respType}> {\n${bodyLines.join("\n")}\n  }`);
    }
  }

  const sortedImports = Array.from(usedTypes).filter((t) => schemas[t]).sort();
  return [
    "// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.",
    "// Run `node packages/contracts/generate.mjs` to regenerate.",
    `import type { ${sortedImports.join(", ")} } from "./types";`,
    "",
    "export * from \"./types\";",
    "",
    "export class Civic1ApiClient {",
    "  constructor(private readonly baseUrl: string, private token?: string) {}",
    "",
    "  setToken(token: string) {",
    "    this.token = token;",
    "  }",
    "",
    "  private async request<T>(path: string, init: RequestInit = {}): Promise<T> {",
    "    const headers: Record<string, string> = {",
    '      "Content-Type": "application/json",',
    "      ...(init.headers as Record<string, string> | undefined),",
    "    };",
    '    if (this.token) headers["Authorization"] = `Bearer ${this.token}`;',
    "    const res = await fetch(`${this.baseUrl}${path}`, { ...init, headers });",
    "    if (!res.ok) {",
    "      const err = await res.json().catch(() => ({ error: res.statusText }));",
    "      throw new Error(err.message || err.error || `HTTP ${res.status}`);",
    "    }",
    "    return res.json() as Promise<T>;",
    "  }",
    "",
    methods.join("\n\n"),
    "}",
    "",
  ].join("\n");
}

function toCamelCase(snake) {
  return snake.replace(/_([a-z0-9])/g, (_, ch) => ch.toUpperCase());
}

function kotlinTypeForSchema(schema) {
  if (!schema) return "Any";
  if (schema.$ref) return refName(schema.$ref);
  switch (schema.type) {
    case "string":
      return "String";
    case "integer":
      return "Int";
    case "number":
      return "Double";
    case "boolean":
      return "Boolean";
    case "array":
      return `List<${kotlinTypeForSchema(schema.items)}>`;
    case "object":
      return "Map<String, Any>";
    default:
      return "Any";
  }
}

function generateKotlinModels(spec) {
  const schemas = spec.components?.schemas ?? {};
  const lines = [
    "// AUTO-GENERATED from packages/contracts/openapi.yaml — DO NOT EDIT.",
    "// Run `node packages/contracts/generate.mjs` to regenerate.",
    "package `in`.xolver.civic1.data.remote",
    "",
    "import com.google.gson.annotations.SerializedName",
    "",
  ];

  for (const [name, schema] of Object.entries(schemas)) {
    if (Array.isArray(schema.enum)) {
      lines.push(`enum class ${name}(val wireValue: String) {`);
      const entries = schema.enum.map((val) => {
        const enumKey = String(val).toUpperCase().replace(/[^A-Z0-9_]/g, "_");
        return `    @SerializedName(${JSON.stringify(String(val))})\n    ${enumKey}(${JSON.stringify(String(val))})`;
      });
      lines.push(entries.join(",\n") + ";");
      lines.push("}");
      lines.push("");
      continue;
    }

    if (schema.type === "object" || schema.properties) {
      const req = new Set(Array.isArray(schema.required) ? schema.required : []);
      const props = Object.entries(schema.properties ?? {});
      if (props.length === 0) {
        lines.push(`class ${name}`);
        lines.push("");
        continue;
      }
      lines.push(`data class ${name}(`);
      const fieldLines = props.map(([prop, propSchema]) => {
        const isRequired = req.has(prop) && !propSchema.nullable;
        const ktType = kotlinTypeForSchema(propSchema);
        const nullableSuffix = isRequired ? "" : "? = null";
        const camel = toCamelCase(prop);
        return `    @SerializedName(${JSON.stringify(prop)})\n    val ${camel}: ${ktType}${nullableSuffix}`;
      });
      lines.push(fieldLines.join(",\n"));
      lines.push(")");
      lines.push("");
    }
  }

  return lines.join("\n");
}

const specText = fs.readFileSync(specPath, "utf8");
const spec = parseYaml(specText);

const outputs = [
  { path: tsTypesPath, content: generateTsTypes(spec) },
  { path: tsClientPath, content: generateTsClient(spec) },
  { path: kotlinModelsPath, content: generateKotlinModels(spec) },
];

if (checkOnly) {
  let drift = false;
  for (const out of outputs) {
    if (!fs.existsSync(out.path)) {
      console.error(`MISSING generated file: ${path.relative(repoRoot, out.path)}`);
      drift = true;
      continue;
    }
    const current = fs.readFileSync(out.path, "utf8").replace(/\r\n/g, "\n");
    const expected = out.content.replace(/\r\n/g, "\n");
    if (current !== expected) {
      console.error(`DRIFT detected in: ${path.relative(repoRoot, out.path)}`);
      drift = true;
    }
  }
  if (drift) {
    console.error("Contract artifacts are out of date. Run: node packages/contracts/generate.mjs");
    process.exit(1);
  }
  console.log("Contract artifacts match packages/contracts/openapi.yaml.");
} else {
  for (const out of outputs) {
    fs.mkdirSync(path.dirname(out.path), { recursive: true });
    fs.writeFileSync(out.path, out.content, "utf8");
    console.log(`Generated ${path.relative(repoRoot, out.path)}`);
  }
}
