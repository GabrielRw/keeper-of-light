#!/usr/bin/env node
// Dependency-direction check for the hexagonal architecture
// (docs/ARCHITECTURE.md §8 "Import rules", docs/IMPLEMENTATION_PLAN.md §2).
//
// Reads `cargo metadata` and fails if any workspace crate depends on a crate it
// is not allowed to. Normal and build dependencies are checked; dev-dependencies
// (test-only) are ignored.
//
// Usage: node scripts/check-architecture.mjs [--manifest-path <Cargo.toml>]

import { execFileSync } from "node:child_process";

const args = process.argv.slice(2);
const manifestIdx = args.indexOf("--manifest-path");
const manifestArgs = manifestIdx >= 0 ? ["--manifest-path", args[manifestIdx + 1]] : [];

/**
 * Rules per workspace crate.
 * - `allow`: the only dependencies permitted (exact names). Use for inner layers.
 * - `deny`: forbidden dependencies (exact names or /regex/). Use for outer layers.
 */
const RULES = {
  // Pure rules: no I/O, no async runtime, no vendor SDKs.
  "pai-domain": { allow: ["thiserror", "serde", "uuid", "time", "sha2"] },
  // Use cases + ports: domain plus small, framework-free utilities.
  "pai-application": { allow: ["pai-domain", "thiserror", "serde", "uuid", "time", "async-trait", "futures"] },
  // Adapters implement application ports; never depend on each other, bootstrap or the UI host.
  "pai-adapters-storage": { deny: [/^pai-adapters-/, "pai-bootstrap", "personal-ai-desktop", /^tauri/] },
  "pai-adapters-model": { deny: [/^pai-adapters-/, "pai-bootstrap", "personal-ai-desktop", /^tauri/] },
  "pai-adapters-documents": { deny: [/^pai-adapters-/, "pai-bootstrap", "personal-ai-desktop", /^tauri/] },
  "pai-adapters-speech": { deny: [/^pai-adapters-/, "pai-bootstrap", "personal-ai-desktop", /^tauri/] },
  // App updates from a local folder (ADR 0014): files only, no network.
  "pai-adapters-update": { deny: [/^pai-adapters-/, "pai-domain", "pai-bootstrap", "personal-ai-desktop", /^tauri/, "ureq", "reqwest"] },
  // Third-party plugins (ADR 0018): packages and a WebAssembly sandbox. No network.
  "pai-adapters-plugins": { deny: [/^pai-adapters-/, "pai-bootstrap", "personal-ai-desktop", /^tauri/, "ureq", "reqwest", "tungstenite"] },
  // Composition root: may use everything except the UI host.
  "pai-bootstrap": { deny: ["personal-ai-desktop", /^tauri/] },
  // Tauri host: bootstrap + application only. No adapters, SQL or model crates.
  "personal-ai-desktop": {
    deny: [/^pai-adapters-/, "pai-domain", "rusqlite", "libsqlite3-sys", "sqlite-vec", /^llama-cpp/, "keyring", /^parakeet/, /^ort/],
  },
};

const meta = JSON.parse(
  execFileSync("cargo", ["metadata", "--format-version", "1", "--no-deps", ...manifestArgs], {
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  }),
);

const matches = (pattern, name) => (pattern instanceof RegExp ? pattern.test(name) : pattern === name);
const violations = [];
const seen = new Set();

for (const pkg of meta.packages) {
  const rule = RULES[pkg.name];
  if (!rule) {
    violations.push(`${pkg.name}: no architecture rule defined (add it to scripts/check-architecture.mjs)`);
    continue;
  }
  seen.add(pkg.name);
  const deps = pkg.dependencies.filter((d) => d.kind !== "dev").map((d) => d.name);
  for (const dep of deps) {
    if (rule.allow && !rule.allow.includes(dep)) {
      violations.push(`${pkg.name} → ${dep}: not in the allowed list for this layer`);
    }
    if (rule.deny?.some((p) => matches(p, dep))) {
      violations.push(`${pkg.name} → ${dep}: forbidden by the dependency direction`);
    }
  }
}

for (const name of Object.keys(RULES)) {
  if (!seen.has(name)) violations.push(`${name}: rule exists but crate is missing from the workspace`);
}

// --- unsafe code: allowed in exactly one documented FFI module (2026-11-16 review) ---
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const root = meta.workspace_root;
const UNSAFE_ALLOWED = new Set(["crates/adapters-storage/src/vec_extension.rs"]);
const UNSAFE_PATTERN = /\bunsafe\s*(\{|fn\b|impl\b|extern\b|trait\b)|allow\s*\(\s*unsafe_code\s*\)/;

function rustFiles(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    if (name === "target" || name === "node_modules" || name.startsWith(".")) continue;
    const path = join(dir, name);
    if (statSync(path).isDirectory()) out.push(...rustFiles(path));
    else if (name.endsWith(".rs")) out.push(path);
  }
  return out;
}

for (const base of ["crates", "apps/desktop/src-tauri/src"]) {
  for (const file of rustFiles(join(root, base))) {
    const rel = relative(root, file);
    if (UNSAFE_ALLOWED.has(rel)) continue;
    readFileSync(file, "utf8")
      .split("\n")
      .forEach((line, i) => {
        const code = line.replace(/\/\/.*$/, "");
        if (UNSAFE_PATTERN.test(code)) violations.push(`${rel}:${i + 1}: unsafe code outside the allowed FFI module`);
      });
  }
}

if (violations.length) {
  console.error("Architecture check FAILED:\n" + violations.map((v) => `  ✗ ${v}`).join("\n"));
  process.exit(1);
}
console.log(`Architecture check passed (${seen.size} crates, unsafe confined to ${[...UNSAFE_ALLOWED].join(", ")}).`);
