package com.kryptx.analyzer

import java.io.File

/** One button in the Build panel: a label and the shell command it runs in the project folder. */
data class BuildAction(val label: String, val cmd: String)

object BuildTools {
    /** Looks at the project folder and offers the matching install/build/test/run commands. */
    fun detect(dir: File): List<BuildAction> {
        if (!dir.isDirectory) return emptyList()
        val names = dir.list()?.toSet() ?: emptySet()
        fun has(n: String) = n in names
        fun ext(e: String) = names.filter { it.endsWith(".$e") }.sorted()
        val out = mutableListOf<BuildAction>()
        if (has("Cargo.toml")) {
            out += BuildAction("Install Rust", "pkg install -y rust")
            out += BuildAction("Build", "cargo build")
            out += BuildAction("Test", "cargo test")
            out += BuildAction("Run", "cargo run")
        }
        if (has("package.json")) {
            out += BuildAction("Install Node", "pkg install -y nodejs")
            out += BuildAction("Install packages", "npm install")
            out += BuildAction("Build", "npm run build")
            out += BuildAction("Test", "npm test")
            out += BuildAction("Run", "npm start")
        }
        if (has("gradlew") || has("build.gradle") || has("build.gradle.kts")) {
            val g = if (has("gradlew")) "sh ./gradlew" else "gradle"
            out += BuildAction("Install Java + Gradle", "pkg install -y openjdk-17 gradle")
            out += BuildAction("Build", "$g assembleDebug --console=plain")
            out += BuildAction("Test", "$g test --console=plain")
        }
        if (has("pom.xml")) {
            out += BuildAction("Install Maven", "pkg install -y openjdk-17 maven")
            out += BuildAction("Build", "mvn -q package")
            out += BuildAction("Test", "mvn -q test")
        }
        if (has("go.mod")) {
            out += BuildAction("Install Go", "pkg install -y golang")
            out += BuildAction("Build", "go build ./...")
            out += BuildAction("Test", "go test ./...")
            out += BuildAction("Run", "go run .")
        }
        if (has("CMakeLists.txt")) {
            out += BuildAction("Install CMake", "pkg install -y cmake clang make")
            out += BuildAction("Build", "cmake -S . -B build && cmake --build build")
        } else if (has("Makefile")) {
            out += BuildAction("Build", "make")
            out += BuildAction("Test", "make test")
        }
        if (has("requirements.txt") || has("pyproject.toml") || has("setup.py") || ext("py").isNotEmpty()) {
            if (has("requirements.txt")) out += BuildAction("Install packages", "pip install -r requirements.txt")
            if (has("pyproject.toml") || has("setup.py")) out += BuildAction("Install project", "pip install -e .")
            out += BuildAction("Test", "python -m pytest -q 2>/dev/null || python -m unittest discover")
            val main = listOf("main.py", "app.py", "__main__.py").firstOrNull { has(it) } ?: ext("py").firstOrNull()
            if (main != null) out += BuildAction("Run $main", "python ${File(main).name.let { "'$it'" }}")
        }
        ext("lua").firstOrNull()?.let { out += BuildAction("Run $it", "lua '$it'") }
        ext("sh").firstOrNull()?.let { out += BuildAction("Run $it", "bash '$it'") }
        ext("c").firstOrNull()?.let { out += BuildAction("Compile + run $it", "clang '$it' -o app && ./app") }
        ext("cpp").firstOrNull()?.let { out += BuildAction("Compile + run $it", "clang++ '$it' -o app && ./app") }
        ext("java").firstOrNull()?.let { out += BuildAction("Compile + run $it", "javac '$it' && java '${it.removeSuffix(".java")}'") }
        if (has("index.html")) out += BuildAction("Serve on port 8080", "python -m http.server 8080")
        out += BuildAction("List files", "ls -la")
        return out.distinctBy { it.label + it.cmd }
    }

    private val risky = listOf(
        Regex("""\brm\s+(-[a-zA-Z]*[rf][a-zA-Z]*\s+)+(/|~|[$]HOME|\*|\.\s*$)"""),
        Regex("""\brm\s+-[a-zA-Z]*r[a-zA-Z]*\s+/"""),
        Regex("""\bmkfs(\.\w+)?\b"""),
        Regex("""\bdd\s+.*\bof=/dev/"""),
        Regex(""":\(\)\s*\{"""),
        Regex("""\bchmod\s+-R\s+0?777\s+/"""),
        Regex("""\bchown\s+-R\s+.*\s+/\s*$"""),
        Regex(""">\s*/dev/(sd|mmcb|block)"""),
        Regex("""\b(curl|wget)\b[^|]*\|\s*(sudo\s+)?(ba|z)?sh\b"""),
    )

    /** Why a command needs a confirmation, or null when it looks ordinary. */
    fun risk(cmd: String): String? = when {
        risky.any { it.containsMatchIn(cmd) } -> "This command can delete a lot, overwrite storage or run code downloaded from the internet."
        else -> null
    }

    private val ansi = Regex("\u001B\\[[0-9;?]*[ -/]*[@-~]|\u001B\\][^\u0007]*\u0007|\r")
    fun clean(s: String) = ansi.replace(s, "")
}
