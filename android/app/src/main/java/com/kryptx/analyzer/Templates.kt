package com.kryptx.analyzer

import java.io.File

class Template(val id: String, val label: String, val about: String, val files: Map<String, String>)

/** One-tap project starters. Each one runs as soon as the toolchain is installed (see the Build tab). */
object Templates {
    val all = listOf(
        Template("empty", "Empty folder", "Just a folder, plus CODEO.md for notes", mapOf("CODEO.md" to "# Project notes\n\nWhat this project is, how to run it, decisions made.\n")),
        Template(
            "web", "Web page", "HTML + CSS + JavaScript, opens in the Web preview",
            mapOf(
                "index.html" to "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n  <title>My page</title>\n  <link rel=\"stylesheet\" href=\"style.css\">\n</head>\n<body>\n  <h1>Hello from Codeo</h1>\n  <button id=\"btn\">Click me</button>\n  <p id=\"out\"></p>\n  <script src=\"script.js\"></script>\n</body>\n</html>\n",
                "style.css" to "body { font-family: system-ui, sans-serif; max-width: 640px; margin: 2rem auto; padding: 0 1rem; }\nbutton { padding: .6rem 1.2rem; border-radius: 999px; border: 0; background: #d97757; color: #fff; font-size: 1rem; }\n",
                "script.js" to "let n = 0;\ndocument.getElementById('btn').addEventListener('click', () => {\n  n++;\n  document.getElementById('out').textContent = 'Clicked ' + n + ' times';\n});\n",
                "CODEO.md" to "# Web page\nOpen index.html in Codeo's Web preview.\n",
            ),
        ),
        Template(
            "python", "Python script", "main.py with a test",
            mapOf(
                "main.py" to "def greet(name: str) -> str:\n    return f\"Hello, {name}!\"\n\n\nif __name__ == \"__main__\":\n    print(greet(\"Codeo\"))\n",
                "test_main.py" to "from main import greet\n\n\ndef test_greet():\n    assert greet(\"A\") == \"Hello, A!\"\n",
                "requirements.txt" to "pytest\n",
                "CODEO.md" to "# Python project\nRun: python main.py\nTest: python -m pytest\n",
            ),
        ),
        Template(
            "rust", "Rust command-line app", "Cargo project",
            mapOf(
                "Cargo.toml" to "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
                "src/main.rs" to "fn main() {\n    println!(\"Hello from Codeo\");\n}\n",
                "CODEO.md" to "# Rust project\nBuild: cargo build\nRun: cargo run\nTest: cargo test\n",
            ),
        ),
        Template(
            "node", "Node.js app", "package.json + index.js",
            mapOf(
                "package.json" to "{\n  \"name\": \"app\",\n  \"version\": \"1.0.0\",\n  \"main\": \"index.js\",\n  \"scripts\": {\n    \"start\": \"node index.js\",\n    \"test\": \"node --test\"\n  }\n}\n",
                "index.js" to "console.log('Hello from Codeo');\n",
                "CODEO.md" to "# Node project\nRun: npm start\n",
            ),
        ),
        Template(
            "bot", "Discord bot (Python)", "discord.py starter; add your token as an environment variable",
            mapOf(
                "bot.py" to "import os\nimport discord\n\nintents = discord.Intents.default()\nintents.message_content = True\nclient = discord.Client(intents=intents)\n\n\n@client.event\nasync def on_ready():\n    print(f\"Logged in as {client.user}\")\n\n\n@client.event\nasync def on_message(message):\n    if message.author == client.user:\n        return\n    if message.content.startswith(\"!ping\"):\n        await message.channel.send(\"pong\")\n\n\nclient.run(os.environ[\"DISCORD_TOKEN\"])\n",
                "requirements.txt" to "discord.py\n",
                "CODEO.md" to "# Discord bot\nCreate a bot at discord.com/developers, then:\nexport DISCORD_TOKEN=...  (never put the token in a file)\npip install -r requirements.txt && python bot.py\n",
            ),
        ),
        Template(
            "c", "C program", "main.c built with clang",
            mapOf(
                "main.c" to "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hello from Codeo\\n\");\n    return 0;\n}\n",
                "CODEO.md" to "# C project\nclang main.c -o app && ./app\n",
            ),
        ),
        Template(
            "lua", "Lua script", "main.lua",
            mapOf("main.lua" to "print(\"Hello from Codeo\")\n", "CODEO.md" to "# Lua project\nlua main.lua\n"),
        ),
        Template(
            "java", "Java program", "Main.java",
            mapOf(
                "Main.java" to "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello from Codeo\");\n    }\n}\n",
                "CODEO.md" to "# Java project\njavac Main.java && java Main\n",
            ),
        ),
    )

    /** Writes the template into [dir] without overwriting existing files. */
    fun create(t: Template, dir: File) {
        dir.mkdirs()
        t.files.forEach { (path, text) ->
            val f = File(dir, path)
            if (!f.exists()) {
                f.parentFile?.mkdirs()
                f.writeText(text)
            }
        }
    }
}
