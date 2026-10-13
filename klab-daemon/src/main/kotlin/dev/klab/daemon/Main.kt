package dev.klab.daemon

import com.github.ajalt.clikt.core.CliktCommand
import com.github.ajalt.clikt.parameters.options.default
import com.github.ajalt.clikt.parameters.options.option
import com.github.ajalt.clikt.parameters.types.int
import dev.klab.daemon.server.DaemonServer

class DaemonCli : CliktCommand(name = "klab-daemon") {
    val port: Int by option(
        "-p", "--port",
        help = "Port for the gRPC daemon server to listen on",
        envvar = "KLAB_DAEMON_PORT"
    )
        .int()
        .default(50051)

    override fun run() {
        val server = DaemonServer(port)
        server.start()
        println("klab-daemon listening on port ${server.boundPort}")
        server.awaitTermination()
    }
}

fun main(args: Array<String>) {
    DaemonCli().main(args)
}

