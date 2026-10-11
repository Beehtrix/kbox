// Root composite build: lets IntelliJ IDEA auto-import klab-daemon when the repo root is opened.
// klab-daemon stays a standalone Gradle build and can still be opened on its own.
rootProject.name = "kotlin-lab-cli"

includeBuild("klab-daemon")
