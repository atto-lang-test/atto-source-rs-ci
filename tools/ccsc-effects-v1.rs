//! Host-only CCSC reference slice; not compiler or guest qualification.
//! Run: rustc --edition=2021 --test tools/ccsc-effects-v1.rs -o /tmp/ccsc-tests && /tmp/ccsc-tests
use std::collections::BTreeSet;
type Effects = BTreeSet<&'static str>;
const PHASES: usize = 5; // construct, execute/poll, await, cancel, drop
type Contract = [Option<Effects>; PHASES];

fn compatible(actual: &Contract, bound: &Contract) -> bool {
    actual.iter().zip(bound).all(|(a,b)| match (a,b) {
        (Some(a), Some(b)) => a.is_subset(b),
        _ => false,
    })
}

// Finite closed graph, one phase at a time. Unknown targets/effects reject.
fn propagate(local: &[Option<Effects>], edges: &[Vec<usize>]) -> Option<Vec<Effects>> {
    if local.len() != edges.len() || edges.iter().flatten().any(|&i| i >= local.len()) {
        return None;
    }
    let mut result: Vec<Effects> = local.iter().cloned().collect::<Option<_>>()?;
    loop {
        let previous = result.clone();
        for (i, targets) in edges.iter().enumerate() {
            for &target in targets {
                result[i].extend(previous[target].iter().copied());
            }
        }
        if previous == result { return Some(result); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn effects(xs: &[&'static str]) -> Effects { xs.iter().copied().collect() }
    fn empty() -> Contract { std::array::from_fn(|_| Some(Effects::new())) }
    #[test] fn unknown_is_not_empty() {
        let mut a = empty(); a[0] = None;
        assert!(!compatible(&a, &empty()));
        assert!(!compatible(&empty(), &a));
    }
    #[test] fn await_is_not_construction() {
        let mut a = empty(); a[2] = Some(effects(&["suspends"]));
        assert!(!compatible(&a, &empty()));
        assert!(compatible(&a, &a));
        let mut wrong = empty(); wrong[0] = Some(effects(&["suspends"]));
        assert!(!compatible(&a, &wrong));
    }
    #[test] fn recursive_effects_propagate() {
        let r = propagate(&[Some(effects(&[])), Some(effects(&["io"]))], &[vec![1],vec![0]]).unwrap();
        assert_eq!(r, vec![effects(&["io"]),effects(&["io"])]);
    }
    #[test] fn unresolved_graph_rejects() {
        assert!(propagate(&[None], &[vec![]]).is_none());
        assert!(propagate(&[Some(effects(&[]))], &[vec![1]]).is_none());
    }
    #[test] fn drop_effect_cannot_disappear() {
        let mut a = empty(); a[4] = Some(effects(&["io"]));
        assert!(!compatible(&a, &empty()));
    }
}

 // Conservative reference for concrete contracts only; generic normalization
 // and lifetime/ownership variance require separate proof machinery.
 #[derive(Clone, Debug, PartialEq, Eq)]
 enum Domain { Actor(u64), TenantActor { vm: u64, actor: u64, incarnation: u64 } }
 #[derive(Clone)]
 struct ConcreteContract {
     effects: Contract,
     required_capabilities: Option<Effects>,
     guarantees: Option<Effects>,
     domain: Option<Domain>,
 }
 fn substitutes(actual: &ConcreteContract, bound: &ConcreteContract) -> bool {
     compatible(&actual.effects, &bound.effects)
         && matches!((&actual.required_capabilities, &bound.required_capabilities),
             (Some(a), Some(b)) if a.is_subset(b))
         && matches!((&actual.guarantees, &bound.guarantees),
             (Some(a), Some(b)) if b.is_subset(a))
         && matches!((&actual.domain, &bound.domain), (Some(a), Some(b)) if a == b)
 }
 #[cfg(test)]
 mod concrete_tests {
     use super::*;
     fn base() -> ConcreteContract {
         ConcreteContract {
             effects: std::array::from_fn(|_| Some(Effects::new())),
             required_capabilities: Some(Effects::new()),
             guarantees: Some(["cleanup"].into_iter().collect()),
             domain: Some(Domain::Actor(1)),
         }
     }
     #[test] fn capability_cannot_widen() {
         let b = base(); let mut a = b.clone();
         assert!(substitutes(&a,&b));
         a.required_capabilities = Some(["network"].into_iter().collect());
         assert!(!substitutes(&a,&b));
     }
     #[test] fn guarantee_cannot_weaken() {
         let b = base(); let mut a = b.clone();
         a.guarantees = Some(Effects::new());
         assert!(!substitutes(&a,&b));
     }
     #[test] fn unknown_domain_rejects() {
         let b = base(); let mut a = b.clone();
         a.domain = None;
         assert!(!substitutes(&a,&b));
     }
     #[test] fn tenant_incarnation_not_interchangeable() {
         let mut b = base();
         b.domain = Some(Domain::TenantActor {vm:1,actor:1,incarnation:1});
         let mut a = b.clone();
         a.domain = Some(Domain::TenantActor {vm:1,actor:1,incarnation:2});
         assert!(!substitutes(&a,&b));
     }
 }
