use crate::metrics::{Proc, Sample};
use std::collections::{BTreeMap, HashSet};

pub fn bundle(path: &str) -> Option<&str> {
    path.find(".app/").map(|i| &path[..i + 4])
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Name,
    Pid,
    Cpu,
    Ram,
    Read,
    Write,
    User,
}
impl Sort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Pid => "PID",
            Self::Cpu => "CPU",
            Self::Ram => "Memory",
            Self::Read => "Read",
            Self::Write => "Write",
            Self::User => "User",
        }
    }
}

pub struct List {
    pub grouped: bool,
    pub sort: Sort,
    pub ascending: bool,
    pub query: String,
    pub expanded: HashSet<String>,
    pub rows: Vec<Row>,
    pub count: usize,
}

impl Default for List {
    fn default() -> Self {
        Self {
            grouped: true,
            sort: Sort::Cpu,
            ascending: false,
            query: String::new(),
            expanded: HashSet::new(),
            rows: Vec::new(),
            count: 0,
        }
    }
}

pub struct Row {
    pub proc: Proc,
    pub key: String,
    pub children: usize,
    pub child: bool,
}

impl List {
    pub fn compare(&self, a: &Proc, b: &Proc) -> std::cmp::Ordering {
        let rank = match self.sort {
            Sort::Cpu => a.cpu.total_cmp(&b.cpu),
            Sort::Ram => a.ram.cmp(&b.ram),
            Sort::Pid => a.pid.cmp(&b.pid),
            Sort::Read => a.read.total_cmp(&b.read),
            Sort::Write => a.write.total_cmp(&b.write),
            Sort::Name => a.name.cmp(&b.name),
            Sort::User => a.user.cmp(&b.user),
        };
        (if self.ascending { rank } else { rank.reverse() }).then_with(|| a.pid.cmp(&b.pid))
    }
    pub fn refresh(&mut self, data: &Sample) {
        let query = self.query.trim().to_lowercase();
        let mut groups = BTreeMap::<&str, Vec<&Proc>>::new();
        let mut items = Vec::new();
        self.rows.clear();
        for p in &data.processes {
            if !query.is_empty()
                && !p.name.to_lowercase().contains(&query)
                && !p.path.to_lowercase().contains(&query)
                && !p.user.to_lowercase().contains(&query)
                && !p.pid.to_string().contains(&query)
            {
                continue;
            }
            if self.grouped {
                let key =
                    bundle(&p.path).unwrap_or(if p.path.is_empty() { &p.name } else { &p.path });
                groups.entry(key).or_default().push(p);
            } else {
                items.push((
                    Row {
                        proc: p.clone(),
                        key: p.path.clone(),
                        children: 0,
                        child: false,
                    },
                    vec![],
                ));
            }
        }
        for (key, mut group) in groups {
            group.sort_unstable_by(|a, b| self.compare(a, b));
            let mut proc = group[0].clone();
            if let Some(app) = bundle(&proc.path) {
                proc.name = app
                    .rsplit('/')
                    .next()
                    .unwrap()
                    .trim_end_matches(".app")
                    .to_owned();
            }
            for p in &group[1..] {
                proc.cpu += p.cpu;
                proc.ram += p.ram;
                proc.read += p.read;
                proc.write += p.write;
                proc.measured |= p.measured;
                proc.rss &= p.rss;
                if proc.user != p.user {
                    proc.user = "Multiple".into();
                }
                proc.pid = proc.pid.min(p.pid);
            }
            items.push((
                Row {
                    proc,
                    key: key.into(),
                    children: group.len(),
                    child: false,
                },
                group,
            ));
        }
        items.sort_unstable_by(|a, b| self.compare(&a.0.proc, &b.0.proc));
        self.count = items.len();
        for (row, group) in items {
            let open = row.children > 1 && self.expanded.contains(&row.key);
            self.rows.push(row);
            if open {
                self.rows.extend(group.into_iter().map(|p| Row {
                    proc: p.clone(),
                    key: p.path.clone(),
                    children: 0,
                    child: true,
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_sort_breaks_ties_by_pid_in_both_directions() {
        let data = Sample {
            processes: [(8, 200), (3, 100), (5, 200)]
                .map(|(pid, ram)| Proc {
                    pid,
                    ram,
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        };
        let mut list = List {
            grouped: false,
            sort: Sort::Ram,
            ..Default::default()
        };
        for (ascending, expected) in [(false, [5, 8, 3]), (true, [3, 5, 8])] {
            list.ascending = ascending;
            list.refresh(&data);
            let pids: Vec<_> = list.rows.iter().map(|row| row.proc.pid).collect();
            assert_eq!(pids, expected);
        }
    }

    #[test]
    fn user_filter_recomputes_group_totals_before_expansion() {
        let mut data = Sample::default();
        for (pid, user, read) in [(1, "Alice", 10.), (2, "Bob", 50.), (3, "Alice", 20.)] {
            data.processes.push(Proc {
                pid,
                user: user.into(),
                path: "/bin/tool".into(),
                read,
                ..Default::default()
            });
        }
        let mut list = List::default();
        list.refresh(&data);
        assert_eq!(list.rows[0].proc.user, "Multiple");
        assert_eq!(list.rows[0].proc.read, 80.);

        list.expanded.insert("/bin/tool".into());
        list.query = "  ALICE ".into();
        list.refresh(&data);
        assert_eq!(list.count, 1);
        assert_eq!(list.rows.len(), 3);
        let group = &list.rows[0];
        assert_eq!(group.children, 2);
        assert_eq!(group.proc.user, "Alice");
        assert_eq!(group.proc.read, 30.);
        assert!(list.rows[1..].iter().all(|r| r.child && r.proc.pid != 2));
    }

    #[test]
    fn nested_apps_and_filtering() {
        let mut list = List::default();
        let mut data = Sample::default();
        for (pid, cpu, path) in [
            (12, 30., "/A.app/Contents/MacOS/A"),
            (24, 22., "/A.app/Helper.app/bin/h"),
            (33, 40., "/bin/tool"),
        ] {
            data.processes.push(Proc {
                pid,
                cpu,
                path: path.into(),
                ram: 100,
                ..Default::default()
            });
        }
        list.expanded.insert("/A.app".into());
        list.refresh(&data);
        assert_eq!(list.count, 2);
        assert_eq!(list.rows.len(), 4);
        assert_eq!(list.rows[0].proc.name, "A");
        assert_eq!(list.rows[0].proc.cpu, 52.);
        assert_eq!(list.rows[0].proc.ram, 200);
        assert_eq!(list.rows[1].proc.pid, 12);
        list.query = "24".into();
        list.refresh(&data);
        assert_eq!(list.rows.len(), 1);
        assert_eq!(list.rows[0].proc.pid, 24);
        list.grouped = false;
        list.query.clear();
        list.refresh(&data);
        assert_eq!(list.rows[0].proc.pid, 33);
    }
}
