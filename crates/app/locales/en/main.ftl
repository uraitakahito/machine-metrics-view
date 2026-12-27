# Screen text (English). The Japanese text is in ../ja/main.ftl with the same keys (tests/locales.rs checks keys and variable names).
# Arguments ({ $name }) are filled in by the screen. Keys starting with upstream- and the key prometheus-unset are written by the server in its answers.

# Header
version = Version { $version }

# Dashboard
not-yet = Reading the values is not built yet.

# Separator for lists
list-separator = { ", " }

# Cannot read the services (written by the server)
prometheus-unset = No Prometheus address is set (MACHINE_METRICS_VIEW_PROMETHEUS_URL)
upstream-slow = no answer in time
upstream-unreachable = cannot connect
upstream-unreadable = unreadable answer
upstream-returned = returned { $status }
upstream-failed = Cannot ask { $service } ({ $why }). Wait a little and reload
