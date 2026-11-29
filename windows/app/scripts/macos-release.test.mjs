// @vitest-environment node
import { expect, test as baseTest } from "vitest";
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

// This macOS workflow uses POSIX executable stubs; Windows CI runs the other script tests.
const test = baseTest.skipIf(process.platform === "win32");

// Exercise the actual upload step with a fake GitHub CLI, without network
// access or changing any releases. This also checks the guard precedes upload.
const workflow = readFileSync(new URL("../../../.github/workflows/macos-release.yml", import.meta.url), "utf8");
function releaseScript(source) {
  // Git may check out YAML with CRLF on Windows. Suite setup still runs
  // there even when the POSIX integration tests are skipped.
  const normalized = source.replace(/\r\n/g, "\n");
  const step = normalized.split("      - name: Tag and draft the macOS release\n")[1];
  const body = step?.split("        run: |\n")[1];
  if (!body) throw new Error("macOS release workflow is missing its upload run block");
  return body.split("\n").map(line => line.replace(/^          /, "")).join("\n");
}

const script = releaseScript(workflow);

baseTest("release script extraction accepts LF and Windows CRLF checkouts", () => {
  const lf = workflow.replace(/\r\n/g, "\n");
  expect(releaseScript(lf.replace(/\n/g, "\r\n"))).toBe(releaseScript(lf));
  expect(releaseScript(lf)).toContain('gh release upload "$RELEASE_TAG"');
});

baseTest("missing upload block produces a descriptive error", () => {
  expect(() => releaseScript("")).toThrow("missing its upload run block");
});

function runRelease(draft, missing = false) {
  const dir = mkdtempSync(join(tmpdir(), "qcbuddy-release-test-"));
  try {
    const bin = join(dir, "bin");
    mkdirSync(bin);
    mkdirSync(join(dir, "dist"));
    writeFileSync(join(dir, "dist", "updater.app.tar.gz"), "archive");
    for (const command of ["node", "git"]) {
      writeFileSync(join(bin, command), "#!/bin/sh\nexit 0\n", { mode: 0o755 });
    }
    writeFileSync(join(bin, "gh"), `#!/bin/sh
if [ "$1 $2" = "release view" ]; then
  if [ "$MISSING" = true ]; then exit 1; fi
  printf '%s\\n' "$DRAFT"
else
  printf '%s\\n' "$*" >> "$CALLS"
fi
`, { mode: 0o755 });
    const calls = join(dir, "calls");
    writeFileSync(calls, "");
    const result = spawnSync("bash", ["-c", script], {
      cwd: dir, encoding: "utf8",
      env: { ...process.env, PATH: `${bin}:${process.env.PATH}`, DRAFT: draft,
        MISSING: String(missing), CALLS: calls, RELEASE_TAG: "qcbuddy-macos-v0.1.7",
        REPO: "test/repo", VERSION: "0.1.7" },
    });
    return { ...result, calls: readFileSync(calls, "utf8") };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

test("published macOS release refuses replacement before uploading any assets", () => {
  const result = runRelease("false");
  expect(result.status).toBe(1);
  expect(result.stdout).toContain("Bump the app version");
  expect(result.calls).toBe("");
});

test.each(["", "null", "unexpected"])("unknown draft status %j fails closed", draft => {
  const result = runRelease(draft);
  expect(result.status).toBe(1);
  expect(result.calls).toBe("");
});

test("draft rebuild still replaces its assets", () => {
  const result = runRelease("true");
  expect(result.status).toBe(0);
  expect(result.calls).toContain("release upload qcbuddy-macos-v0.1.7");
  expect(result.calls).toContain("--clobber");
  expect(result.calls).not.toContain("release create");
});

test("first build still creates a draft release", () => {
  const result = runRelease("", true);
  expect(result.status).toBe(0);
  expect(result.calls).toContain("release create qcbuddy-macos-v0.1.7");
  expect(result.calls).toContain("--draft");
  expect(result.calls).not.toContain("release upload");
});
