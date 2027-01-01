const SECTOR: u64 = 512;
const KIB: u64 = 1024;
const IDLE_FIELDS: [usize; 2] = [3, 4];
const TIME_FIELDS: usize = 8;
const NO_DESTINATION: &str = "00000000";
const LOOPBACK: &str = "lo";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Times {
    pub busy: u64,
    pub total: u64,
}

impl Times {
    pub fn with(self, more: Self) -> Self {
        Self {
            busy: self.busy.saturating_add(more.busy),
            total: self.total.saturating_add(more.total),
        }
    }
}

pub fn processor_times(stat: &str) -> Vec<(Option<usize>, Times)> {
    let lines = stat.lines().take_while(|line| line.starts_with("cpu"));
    lines.map(|line| (core(line), times(line))).collect()
}

fn core(line: &str) -> Option<usize> {
    let name = line.split_whitespace().next()?;
    name.strip_prefix("cpu")?.parse().ok()
}

fn times(line: &str) -> Times {
    let fields = line.split_whitespace().skip(1).take(TIME_FIELDS);
    let spent = fields.map(|field| field.parse::<u64>().unwrap_or(0));
    spent
        .enumerate()
        .fold(Times::default(), |sum, (index, ticks)| {
            let busy = if IDLE_FIELDS.contains(&index) {
                0
            } else {
                ticks
            };
            Times {
                busy: sum.busy.saturating_add(busy),
                total: sum.total.saturating_add(ticks),
            }
        })
}

pub fn memory_line(meminfo: &str, name: &str) -> Option<u64> {
    let named = |line: &&str| {
        line.strip_prefix(name)
            .is_some_and(|rest| rest.starts_with(':'))
    };
    let line = meminfo.lines().find(named)?;
    let amount: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(amount.saturating_mul(KIB))
}

pub fn way_out(routes: &str) -> Option<&str> {
    routes.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let name = fields.next()?;
        (fields.next()? == NO_DESTINATION).then_some(name)
    })
}

pub fn network_bytes(devices: &str, only: Option<&str>) -> Option<[u64; 2]> {
    let mut total = None;
    for line in devices.lines() {
        let Some((name, counts)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim();
        if name == LOOPBACK || only.is_some_and(|only| only != name) {
            continue;
        }
        let counts: Vec<&str> = counts.split_whitespace().collect();
        let count = |index: usize| counts.get(index)?.parse::<u64>().ok();
        if let (Some(received), Some(sent)) = (count(0), count(8)) {
            add(&mut total, [received, sent]);
        }
    }
    total
}

pub fn disk_bytes(diskstats: &str) -> impl Iterator<Item = (&str, [u64; 2])> {
    diskstats.lines().filter_map(|line| {
        let mut fields = line.split_whitespace().skip(2);
        let name = fields.next()?;
        let read: u64 = fields.nth(2)?.parse().ok()?;
        let written: u64 = fields.nth(3)?.parse().ok()?;
        Some((
            name,
            [read, written].map(|count| count.saturating_mul(SECTOR)),
        ))
    })
}

fn add(total: &mut Option<[u64; 2]>, more: [u64; 2]) {
    let [first, second] = total.unwrap_or_default();
    *total = Some([
        first.saturating_add(more[0]),
        second.saturating_add(more[1]),
    ]);
}

pub fn own_ticks(stat: &str) -> Option<u64> {
    let (_, fields) = stat.rsplit_once(')')?;
    let mut fields = fields.split_whitespace().skip(11);
    let user: u64 = fields.next()?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    Some(user.saturating_add(system))
}

pub fn own_memory(rollup: &str) -> Option<u64> {
    memory_line(rollup, "Pss")
}
