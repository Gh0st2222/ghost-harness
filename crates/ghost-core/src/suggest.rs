//! Finds the command that tests a project, so that a team doesn't begin without a check only because nobody thought of one.
//!
//! It looks at the names of files and reads the few that say how a project is tested. Nothing is run.

use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Check {
    pub command: String,
    /// Where it was found, for the user.
    pub from: String,
}

/// The likeliest check of a project. A script that somebody wrote for it comes before what its language brings along.
pub fn check(project: &Path) -> Option<Check> {
    let found = |command: String, from: &str| Some(Check { command, from: from.into() });
    let has = |f: &str| project.join(f).is_file();
    let text = |f: &str| std::fs::read_to_string(project.join(f)).unwrap_or_default();
    for name in ["check", "ci", "verify", "test", "tests", "run-tests"] {
        for dir in ["", "scripts\\", "tools\\", "ci\\"] {
            for end in ["ps1", "cmd", "bat"] {
                let f = format!("{dir}{name}.{end}");
                // One that asks for something can't run by itself.
                if has(&f) && !text(&f).to_lowercase().contains("mandatory") {
                    return found(format!(".\\{f}"), &f);
                }
            }
        }
    }
    if has("package.json") {
        let v: Value = serde_json::from_str(text("package.json").trim_start_matches('\u{feff}')).unwrap_or_default();
        let real = |n: &str| v["scripts"][n].as_str().is_some_and(|s| !s.trim().is_empty() && !s.contains("no test specified") && !s.contains("--watch"));
        if let Some(name) = ["check", "ci", "verify", "test", "typecheck", "build"].iter().copied().find(|n| real(n)) {
            let (tool, fresh) = if has("pnpm-lock.yaml") { ("pnpm", "pnpm install --frozen-lockfile") } else if has("yarn.lock") { ("yarn", "yarn install --frozen-lockfile") } else if has("bun.lock") || has("bun.lockb") { ("bun", "bun install --frozen-lockfile") } else if has("package-lock.json") { ("npm", "npm ci") } else { ("npm", "npm install") };
            let run = if name == "test" && tool == "npm" { "npm test".into() } else { format!("{tool} run {name}") };
            // Each agent has a copy of its own, and what is installed isn't in it.
            let needs = ["dependencies", "devDependencies"].iter().any(|k| v[*k].as_object().is_some_and(|o| !o.is_empty()));
            return found(if needs { format!("if (-not (Test-Path node_modules)) {{ {fresh} }}; {run}") } else { run }, "package.json");
        }
    }
    if has("Cargo.toml") {
        return found(if text("Cargo.toml").contains("[workspace]") { "cargo test --workspace" } else { "cargo test" }.into(), "Cargo.toml");
    }
    if has("go.mod") {
        return found("go test ./...".into(), "go.mod");
    }
    if has("package.blood") {
        return found("blood test".into(), "package.blood");
    }
    let here: Vec<String> = std::fs::read_dir(project).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    if let Some(f) = here.iter().find(|f| f.ends_with(".sln") || f.ends_with(".slnx") || f.ends_with(".csproj")) {
        return found("dotnet test".into(), f);
    }
    if has("gradlew.bat") {
        return found(".\\gradlew.bat test".into(), "gradlew.bat");
    }
    if has("pom.xml") {
        return found("mvn -q test".into(), "pom.xml");
    }
    if has("pytest.ini") || text("pyproject.toml").contains("pytest") {
        return found("python -m pytest -q".into(), if has("pytest.ini") { "pytest.ini" } else { "pyproject.toml" });
    }
    let tests = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| { let n = e.file_name().to_string_lossy().to_string(); n.starts_with("test_") && n.ends_with(".py") });
    if tests(project) || tests(&project.join("tests")) {
        return found("python -m pytest -q".into(), "the tests in Python");
    }
    for name in ["check", "test"] {
        if let Some(f) = ["Makefile", "makefile", "justfile"].iter().find(|f| text(f).lines().any(|l| l.starts_with(&format!("{name}:")))) {
            return found(format!("{} {name}", if *f == "justfile" { "just" } else { "make" }), f);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_tests_a_project() {
        let d = std::env::temp_dir().join(format!("ghost-suggest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("scripts")).unwrap();
        let put = |f: &str, t: &str| std::fs::write(d.join(f), t).unwrap();
        let is = |c: &str, f: &str| assert_eq!(check(&d), Some(Check { command: c.into(), from: f.into() }));
        assert_eq!(check(&d), None);
        put("Makefile", "all:\n\tcc a.c\ntest: all\n\t./a\n");
        is("make test", "Makefile");
        put("test_one.py", "");
        is("python -m pytest -q", "the tests in Python");
        put("Cargo.toml", "[workspace]\nmembers = []\n");
        is("cargo test --workspace", "Cargo.toml");
        // The line that npm writes by itself tests nothing.
        put("package.json", r#"{"scripts": {"test": "echo \"Error: no test specified\" && exit 1", "dev": "vite"}}"#);
        is("cargo test --workspace", "Cargo.toml");
        put("package.json", r#"{"scripts": {"test": "node test.mjs", "build": "vite build"}}"#);
        is("npm test", "package.json");
        put("package-lock.json", "{}");
        put("package.json", r#"{"scripts": {"test": "vitest run", "check": "npm run lint && npm test"}, "devDependencies": {"vitest": "3"}}"#);
        is("if (-not (Test-Path node_modules)) { npm ci }; npm run check", "package.json");
        put("scripts/ci.ps1", "cargo test");
        is(".\\scripts\\ci.ps1", "scripts\\ci.ps1");
        put("scripts/check.ps1", "param([Parameter(Mandatory)][string]$App)");
        is(".\\scripts\\ci.ps1", "scripts\\ci.ps1");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
