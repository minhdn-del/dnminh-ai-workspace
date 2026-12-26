import { execFileSync } from "node:child_process";
import process from "node:process";

/** Label recorded when neither CI nor a git checkout can name the commit. */
export const UNKNOWN_SOURCE_COMMIT = "khong-ro";

/**
 * Choose the commit recorded in a build: CI's GITHUB_SHA first, then the local
 * checkout, then a fixed label. Keep in step with pick_commit in
 * src-tauri/build.rs, which stamps the startup log the same way.
 */
export function pickSourceCommit(githubSha?: string | null, gitHead?: string | null): string {
  for (const candidate of [githubSha, gitHead]) {
    const value = (candidate ?? "").trim();
    if (/^[0-9a-f]{7,}$/i.test(value)) {
      return value.slice(0, 7).toLowerCase();
    }
  }
  return UNKNOWN_SOURCE_COMMIT;
}

/**
 * Read the commit of the checkout at `root`. Any git failure (not installed,
 * not a checkout, refused ownership) falls back instead of failing the build.
 */
export function readSourceCommit(
  root: string,
  env: Record<string, string | undefined> = process.env,
): string {
  let gitHead: string | null = null;
  try {
    gitHead = execFileSync("git", ["rev-parse", "--short=7", "HEAD"], {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
      windowsHide: true,
    });
  } catch {
    gitHead = null;
  }
  return pickSourceCommit(env.GITHUB_SHA, gitHead);
}
