plugins {
    kotlin("jvm") version "2.4.20"
    application
}

group = "dev.klab"
version = "0.1.0-SNAPSHOT"

repositories {
    mavenCentral()
}

dependencies {
    testImplementation(kotlin("test"))
}

kotlin {
    jvmToolchain(21)
}

application {
    mainClass = "dev.klab.daemon.MainKt"
}

tasks.test {
    useJUnitPlatform()
}
