// Run from the repository root. Audit the exact IPC keys, including TypeScript
// spreads, and save a numbered listing for the separate manual Rust API review.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import ts from "typescript";

const read = (p) => fs.readFileSync(p, "utf8");
const cap = JSON.parse(read("src-tauri/capabilities/main.json"));
const commands = read("src-tauri/src/commands.rs");
const declarations = new Map();
for (const m of commands.matchAll(
  /#\[tauri::command\]\s+pub (?:async )?fn (\w+)\s*\(([^)]*)\)/gs,
)) {
  const keys = [...m[2].matchAll(/(?:^|,)\s*(\w+)\s*:/g)]
    .map((x) => x[1])
    .filter((k) => !["app", "store", "http", "notifier", "sync", "cache"].includes(k))
    .map((k) => k.replace(/_(.)/g, (_, c) => c.toUpperCase()))
    .sort();
  declarations.set(m[1], keys);
}
assert.equal(declarations.size, 25);
const names = [...declarations.keys()].sort();
assert.deepEqual(
  [...read("src-tauri/build.rs").matchAll(/"(\w+)"/g)].map((m) => m[1]).sort(),
  names,
);
assert.deepEqual(
  [...read("src-tauri/src/lib.rs").matchAll(/commands::(\w+)/g)]
    .map((m) => m[1])
    .sort(),
  names,
);
assert.deepEqual(
  cap.permissions
    .filter((s) => s.startsWith("allow-"))
    .map((s) => s.slice(6).replaceAll("-", "_"))
    .sort(),
  names,
);
assert.equal(cap.local, true);
assert.deepEqual(cap.windows, ["main"]);
assert.equal(cap.remote, undefined);

const parsed = ts.parseJsonConfigFileContent(
  JSON.parse(read("tsconfig.json")),
  ts.sys,
  ".",
);
const program = ts.createProgram(["src/api/ipc.ts"], parsed.options);
const checker = program.getTypeChecker(),
  calls = [];
function visit(node) {
  if (
    ts.isCallExpression(node) &&
    ts.isIdentifier(node.expression) &&
    node.expression.text === "invoke"
  ) {
    const [name, payload] = node.arguments;
    assert.ok(ts.isStringLiteral(name));
    const keys = payload
      ? checker
          .getTypeAtLocation(payload)
          .getProperties()
          .map((s) => s.name)
          .sort()
      : [];
    assert.deepEqual(
      keys,
      declarations.get(name.text),
      `IPC payload: ${name.text}`,
    );
    calls.push(name.text);
  }
  ts.forEachChild(node, visit);
}
visit(program.getSourceFile("src/api/ipc.ts"));
assert.deepEqual(calls.sort(), names);

// Verify all package, lockfile, Tauri, Rust, and frontend version declarations stay in lockstep.
const pkg = JSON.parse(read("package.json"));
const lock = JSON.parse(read("package-lock.json"));
const tauriConf = JSON.parse(read("src-tauri/tauri.conf.json"));
const cargoToml = read("src-tauri/Cargo.toml");
const cargoVersion = cargoToml.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
const appStore = read("src/stores/app.ts");
const appVersion = appStore.match(/export const APP_VERSION\s*=\s*"([^"]+)"/)?.[1];
const expectedVersion = pkg.version;
assert.ok(expectedVersion, "package.json missing version");
assert.equal(lock.version, expectedVersion, "package-lock.json root version mismatch");
assert.equal(
  lock.packages?.[""]?.version,
  expectedVersion,
  "package-lock.json root package version mismatch",
);
assert.equal(cargoVersion, expectedVersion, "src-tauri/Cargo.toml version mismatch");
assert.equal(tauriConf.version, expectedVersion, "src-tauri/tauri.conf.json version mismatch");
assert.equal(appVersion, expectedVersion, "src/stores/app.ts APP_VERSION mismatch");

const files = [
  "src-tauri/Cargo.toml",
  "src-tauri/build.rs",
  ...fs
    .readdirSync("src-tauri/src", { recursive: true })
    .filter((p) => p.endsWith(".rs"))
    .sort()
    .map((p) => path.join("src-tauri/src", p)),
];
fs.mkdirSync(".verification", { recursive: true });
fs.writeFileSync(
  ".verification/rust-source.txt",
  files
    .map(
      (p) =>
        `${p}\n` +
        read(p)
          .trimEnd()
          .split(/\r?\n/)
          .map((s, i) => `${i + 1}: ${s}`)
          .join("\n"),
    )
    .join("\n\n"),
);
console.log(
  `IPC OK  ${names.length} declarations = manifest = handler = main ACL = typed frontend calls`,
);
console.log(
  "Arguments OK  all Rust snake_case / TypeScript camelCase payloads matched",
);
console.log(
  `Versions OK  all 6 declarations aligned at v${expectedVersion}`,
);
console.log(
  `Manual review listing: ${files.length} files -> .verification/rust-source.txt`,
);
