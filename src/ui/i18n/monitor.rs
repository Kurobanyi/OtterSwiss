//! IN-02: textos del Monitor de procesos y conexiones en español e inglés.

#[derive(Debug, Clone)]
pub struct MonitorStrings {
    pub tab_title: &'static str,
    pub section_title: &'static str,
    pub section_desc: &'static str,
    pub subtab_processes: &'static str,
    pub subtab_connections: &'static str,
    pub search_placeholder: &'static str,
    pub th_pid: &'static str,
    pub th_name: &'static str,
    pub th_cpu: &'static str,
    pub th_ram: &'static str,
    pub th_disk: &'static str,
    pub th_proto: &'static str,
    pub th_local: &'static str,
    pub th_remote: &'static str,
    pub th_state: &'static str,
    pub th_owner: &'static str,
    pub action_kill: &'static str,
    pub protected_badge: &'static str,
    pub confirm_kill_title: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub confirm_kill_desc: &'static str,
    pub process_killed: fn(&dyn std::fmt::Display, &dyn std::fmt::Display) -> String,
    pub filter_all: &'static str,
    pub filter_tcp: &'static str,
    pub filter_udp: &'static str,
    pub filter_listening: &'static str,
    pub filter_established: &'static str,
    pub empty_processes: &'static str,
    pub empty_connections: &'static str,
    pub chart_cpu_title: &'static str,
    pub chart_ram_title: &'static str,
    pub chart_total_label: &'static str,
    pub chart_selected_label: &'static str,
    pub chart_hint_select: &'static str,
    pub chart_clear_selection: &'static str,
}

impl PartialEq for MonitorStrings {
    fn eq(&self, other: &Self) -> bool {
        self.tab_title == other.tab_title
            && self.section_title == other.section_title
            && self.section_desc == other.section_desc
            && self.subtab_processes == other.subtab_processes
            && self.subtab_connections == other.subtab_connections
            && self.search_placeholder == other.search_placeholder
            && self.th_pid == other.th_pid
            && self.th_name == other.th_name
            && self.th_cpu == other.th_cpu
            && self.th_ram == other.th_ram
            && self.th_disk == other.th_disk
            && self.th_proto == other.th_proto
            && self.th_local == other.th_local
            && self.th_remote == other.th_remote
            && self.th_state == other.th_state
            && self.th_owner == other.th_owner
            && self.action_kill == other.action_kill
            && self.protected_badge == other.protected_badge
            && std::ptr::fn_addr_eq(self.confirm_kill_title, other.confirm_kill_title)
            && self.confirm_kill_desc == other.confirm_kill_desc
            && std::ptr::fn_addr_eq(self.process_killed, other.process_killed)
            && self.filter_all == other.filter_all
            && self.filter_tcp == other.filter_tcp
            && self.filter_udp == other.filter_udp
            && self.filter_listening == other.filter_listening
            && self.filter_established == other.filter_established
            && self.empty_processes == other.empty_processes
            && self.empty_connections == other.empty_connections
            && self.chart_cpu_title == other.chart_cpu_title
            && self.chart_ram_title == other.chart_ram_title
            && self.chart_total_label == other.chart_total_label
            && self.chart_selected_label == other.chart_selected_label
            && self.chart_hint_select == other.chart_hint_select
            && self.chart_clear_selection == other.chart_clear_selection
    }
}

pub static ES: MonitorStrings = MonitorStrings {
    tab_title: "Procesos",
    section_title: "Monitor de procesos y conexiones",
    section_desc: "Supervisa el rendimiento del sistema en tiempo real, finaliza procesos colgados y revisa conexiones de red activas.",
    subtab_processes: "Procesos activos",
    subtab_connections: "Conexiones de red",
    search_placeholder: "Buscar por nombre, PID o dirección…",
    th_pid: "PID",
    th_name: "Proceso",
    th_cpu: "CPU %",
    th_ram: "Memoria RAM",
    th_disk: "Disco (Tasa)",
    th_proto: "Proto",
    th_local: "Dirección local",
    th_remote: "Dirección remota",
    th_state: "Estado",
    th_owner: "Dueño",
    action_kill: "Finalizar proceso",
    protected_badge: "Sistema protegido",
    confirm_kill_title: |name, pid| format!("¿Finalizar el proceso «{name}» (PID {pid})?"),
    confirm_kill_desc: "Si el proceso tiene datos sin guardar, se perderán. Los procesos críticos del sistema están protegidos.",
    process_killed: |name, pid| format!("El proceso «{name}» (PID {pid}) fue finalizado."),
    filter_all: "Todos",
    filter_tcp: "TCP",
    filter_udp: "UDP",
    filter_listening: "Escuchando",
    filter_established: "Establecidas",
    empty_processes: "Ningún proceso coincide con la búsqueda.",
    empty_connections: "Ninguna conexión de red coincide con los filtros.",
    chart_cpu_title: "Uso de CPU en vivo",
    chart_ram_title: "Memoria RAM en uso",
    chart_total_label: "Total del sistema",
    chart_selected_label: "Proceso seleccionado",
    chart_hint_select: "Haz clic en un proceso de la tabla para resaltar cuánto abarca en la gráfica.",
    chart_clear_selection: "Quitar selección",
};

pub static EN: MonitorStrings = MonitorStrings {
    tab_title: "Processes",
    section_title: "Process monitor & network connections",
    section_desc: "Monitor system performance in live, terminate unresponsive processes and inspect active network connections.",
    subtab_processes: "Active Processes",
    subtab_connections: "Network Connections",
    search_placeholder: "Search by name, PID or address…",
    th_pid: "PID",
    th_name: "Process",
    th_cpu: "CPU %",
    th_ram: "Memory RAM",
    th_disk: "Disk (Rate)",
    th_proto: "Proto",
    th_local: "Local Address",
    th_remote: "Remote Address",
    th_state: "State",
    th_owner: "Owner",
    action_kill: "End process",
    protected_badge: "Protected system",
    confirm_kill_title: |name, pid| format!("End process \"{name}\" (PID {pid})?"),
    confirm_kill_desc: "Any unsaved data in this process will be lost. Critical system processes are protected.",
    process_killed: |name, pid| format!("Process \"{name}\" (PID {pid}) has been terminated."),
    filter_all: "All",
    filter_tcp: "TCP",
    filter_udp: "UDP",
    filter_listening: "Listening",
    filter_established: "Established",
    empty_processes: "No process matches the search.",
    empty_connections: "No network connection matches the filters.",
    chart_cpu_title: "Live CPU Usage",
    chart_ram_title: "RAM Memory in Use",
    chart_total_label: "System total",
    chart_selected_label: "Selected process",
    chart_hint_select: "Click any process in the table to highlight its share on the live graph.",
    chart_clear_selection: "Clear selection",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// IN-06: ningún texto vacío y los que llevan puntos suspensivos usan «…».
    #[test]
    fn textos_completos() {
        for s in [&ES, &EN] {
            let fields = [
                s.tab_title,
                s.section_title,
                s.section_desc,
                s.subtab_processes,
                s.subtab_connections,
                s.search_placeholder,
                s.th_pid,
                s.th_name,
                s.th_cpu,
                s.th_ram,
                s.th_disk,
                s.th_proto,
                s.th_local,
                s.th_remote,
                s.th_state,
                s.th_owner,
                s.action_kill,
                s.protected_badge,
                s.confirm_kill_desc,
                s.filter_all,
                s.filter_tcp,
                s.filter_udp,
                s.filter_listening,
                s.filter_established,
                s.empty_processes,
                s.empty_connections,
                s.chart_cpu_title,
                s.chart_ram_title,
                s.chart_total_label,
                s.chart_selected_label,
                s.chart_hint_select,
                s.chart_clear_selection,
            ];
            for f in fields {
                assert!(!f.trim().is_empty());
                assert!(!f.contains("..."), "usar «…»: {f}");
            }
        }
    }
}
