```compile_fail,E0451
use scripts::modules::unsupported_settings::RefillPlan;
let _ = RefillPlan { copper: None };
```

```compile_fail,E0451
use scripts::modules::unsupported_settings::CopperRefill;
let _ = CopperRefill { count: 99 };
```

```compile_fail,E0451
use scripts::modules::unsupported_settings::QuestItemsPlan;
let _ = QuestItemsPlan { keep_off: true };
```

```compile_fail,E0616
use scripts::modules::unsupported_settings::RefillPlan;
fn read(plan: &RefillPlan) -> bool {
    plan.copper.is_some()
}
```

```compile_fail,E0616
use scripts::modules::unsupported_settings::CopperRefill;
fn read(copper: &CopperRefill) -> i32 {
    copper.count
}
```

```compile_fail,E0616
use scripts::modules::unsupported_settings::QuestItemsPlan;
fn read(plan: &QuestItemsPlan) -> bool {
    plan.keep_off
}
```

```compile_fail,E0308
use scripts::modules::unsupported_settings::RefillPlan;
fn twice(plan: &RefillPlan) -> RefillPlan {
    plan.clone()
}
```

```compile_fail,E0382
use scripts::modules::unsupported_settings::RefillPlan;
fn twice(plan: RefillPlan) -> (RefillPlan, RefillPlan) {
    (plan, plan)
}
```

```compile_fail,E0308
use scripts::modules::unsupported_settings::CopperRefill;
fn twice(copper: &CopperRefill) -> CopperRefill {
    copper.clone()
}
```

```compile_fail,E0308
use scripts::modules::unsupported_settings::QuestItemsPlan;
fn twice(plan: &QuestItemsPlan) -> QuestItemsPlan {
    plan.clone()
}
```

```compile_fail,E0308
use scripts::modules::refill::Refill;
fn twice(refill: &Refill) -> Refill {
    refill.clone()
}
```

```compile_fail,E0382
use scripts::modules::refill::Refill;
fn twice(refill: Refill) -> (Refill, Refill) {
    (refill, refill)
}
```

```compile_fail,E0308
use scripts::modules::quest_items::QuestItems;
fn twice(items: &QuestItems) -> QuestItems {
    items.clone()
}
```

```compile_fail,E0308
use scripts::modules::party_selection::PartySelection;
fn twice(party: &PartySelection) -> PartySelection {
    party.clone()
}
```

```compile_fail,E0308
use scripts::modules::quest_launch::QuestLaunch;
fn twice(launch: &QuestLaunch) -> QuestLaunch {
    launch.clone()
}
```

```compile_fail,E0382
use scripts::modules::unsupported_settings::SupportedRun;
fn twice(run: SupportedRun<'_>) {
    let first = run.into_parts();
    let second = run.into_parts();
}
```

```compile_fail,E0308
use scripts::modules::unsupported_settings::SupportedRun;
fn twice<'c>(run: &SupportedRun<'c>) -> SupportedRun<'c> {
    run.clone()
}
```

```
use scripts::modules::refill::Refill;
use scripts::modules::unsupported_settings::SupportedRun;
fn once(run: SupportedRun<'_>) -> Refill {
    Refill::new(run.into_parts().refill)
}
```
