import com.google.protobuf.gradle.id

plugins {
    kotlin("jvm") version "2.4.20"
    application
    id("com.google.protobuf") version "0.9.4"
}

group = "dev.klab"
version = "0.1.0-SNAPSHOT"

repositories {
    mavenCentral()
}

val grpcVersion = "1.75.0"
val grpcKotlinVersion = "1.4.1"
val protobufVersion = "3.25.5"
val coroutinesVersion = "1.9.0"

dependencies {
    implementation("io.grpc:grpc-kotlin-stub:$grpcKotlinVersion")
    implementation("io.grpc:grpc-protobuf:$grpcVersion")
    implementation("io.grpc:grpc-stub:$grpcVersion")
    implementation("io.grpc:grpc-netty-shaded:$grpcVersion")
    implementation("io.grpc:grpc-inprocess:$grpcVersion")
    implementation("com.google.protobuf:protobuf-kotlin:$protobufVersion")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:$coroutinesVersion")
    implementation("com.github.ajalt.clikt:clikt:4.4.0")
    testImplementation(kotlin("test"))
}

protobuf {
    protoc {
        artifact = "com.google.protobuf:protoc:$protobufVersion"
    }
    plugins {
        id("grpc") {
            artifact = "io.grpc:protoc-gen-grpc-java:$grpcVersion"
        }
        id("grpckt") {
            artifact = "io.grpc:protoc-gen-grpc-kotlin:$grpcKotlinVersion:jdk8@jar"
        }
    }
    generateProtoTasks {
        all().forEach {
            it.plugins {
                id("grpc")
                id("grpckt")
            }
            it.builtins {
                id("kotlin")
            }
        }
    }
}

sourceSets {
    main {
        proto {
            srcDir("../proto")
        }
    }
}

kotlin {
    jvmToolchain(21)
}

application {
    mainClass = "dev.klab.daemon.MainKt"
    // Required to get rid of JNA usage warnings on JVM 24+
    // See:
    // - JEP 471: Deprecate the Memory-Access Methods in sun.misc.Unsafe for Removal
    // - JEP 472: Prepare to Restrict the Use of JNI
    // - JEP 454: Foreign Function & Memory API
    applicationDefaultJvmArgs = listOf(
        "--enable-native-access=ALL-UNNAMED",
        "--sun-misc-unsafe-memory-access=allow"
    )
}

tasks.test {
    useJUnitPlatform()
}
