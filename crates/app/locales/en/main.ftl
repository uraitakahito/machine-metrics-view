# Screen text (English). The Japanese text is in ../ja/main.ftl with the same keys (tests/locales.rs checks keys and variable names).
# Arguments ({ $name }) are filled in by the screen. Keys starting with upstream- and the key prometheus-unset are written by the server in its answers.

# Head
version = Version { $version }
read-at = Values read at { $at }

# Reading
loading = Loading
reload = Reload
server-unreachable = Cannot reach the server
server-returned = The server returned { $status }
server-unreadable = Cannot read the server's answer
no-value = No value
stale = Old values (not read for more than { $seconds } seconds)

# Cards of the current values
card-cpu = CPU
cpu-cores = Mean of { $cores } cores
card-load = Load
card-memory = Memory
memory-of = { $total } in all
memory-swap = Swap { $swap }
card-pressure = Memory pressure
pressure-normal = Normal
pressure-warn = Warning
pressure-critical = Critical
card-temperature = Temperature (hottest sensor)
card-network = Network
network-values = In { $receive } · out { $transmit }
card-disk = Disk
disk-values = Read { $read } · written { $written }

# Tables
glow = Glow
glow-note = Left: a pillar per core (height is usage; the lines across are the last minute, fainter when older). Right: a ring of containers (size is memory, brightness is CPU). The ground colour is memory pressure, and it pulses from warning up.
glow-no-cpu = CPU could not be read, so the pillars are off (the CPU card below says why).
containers = Containers (most CPU first)
processes = Processes (most CPU first)
column-name = Name
column-cpu = CPU
column-memory = Memory

# Line charts
charts = Over time
window-hour = 1 hour
window-day = 24 hours
chart-empty = No values in this window
chart-cpu = CPU (per core)
chart-load = Load
chart-memory = Memory
chart-network = Network
chart-disk = Disk
chart-containers = Container CPU
chart-container-memory = Container memory
core = Core { $core }
memory-active = Active
memory-wired = Wired
memory-compressed = Compressed
memory-total = Total
memory-swap-used = Swap
flow-receive = In
flow-transmit = Out
flow-read = Read
flow-written = Written

# Separator for lists
list-separator = { ", " }

# Cannot read the services (written by the server)
prometheus-unset = No Prometheus address is set (MACHINE_METRICS_VIEW_PROMETHEUS_URL)
upstream-slow = no answer in time
upstream-unreachable = cannot connect
upstream-unreadable = unreadable answer
upstream-returned = returned { $status }
upstream-failed = Cannot ask { $service } ({ $why }). Wait a little and reload
