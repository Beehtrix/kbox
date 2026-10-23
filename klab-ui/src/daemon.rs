pub enum DaemonState {
    Initializing,
    Connected,
    Failed(String)
}