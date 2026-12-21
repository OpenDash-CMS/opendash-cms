//! Own process: SiteCacheEpoch is shared by all writers in a server.
use opendash_engine::{
    cache::SiteCacheEpoch,
    page_cache::{FullPageCache, Key, Lookup, Reason},
};
use std::sync::Arc;

fn key(id: usize) -> Key {
    Key {
        epoch: SiteCacheEpoch::global().current(),
        maintenance: 0,
        generation: 1,
        origin: "https://example.org".into(),
        path: format!("/{id}"),
        locale: "en".into(),
        theme: "starter".into(),
        target: "page".into(),
    }
}

#[tokio::test]
async fn full_page_cache_lru_limits_and_flights() {
    let cache = Arc::new(FullPageCache::new(true));
    let Lookup::Build(leader) = cache.lookup(key(0)).await else {
        panic!()
    };
    let follower = cache.lookup(key(0));
    let (lookup, published) = tokio::join!(follower, async {
        tokio::task::yield_now().await;
        leader.publish("one".into())
    });
    published.unwrap();
    assert!(matches!(lookup,Lookup::Hit(s) if &*s=="one"));
    for n in 1..256 {
        let Lookup::Build(leader) = cache.lookup(key(n)).await else {
            panic!()
        };
        leader.publish("two".into()).unwrap();
    }
    assert!(matches!(cache.lookup(key(0)).await, Lookup::Hit(_)));
    let Lookup::Build(next) = cache.lookup(key(256)).await else {
        panic!()
    };
    next.publish("next".into()).unwrap();
    assert_eq!(cache.stats().evictions, 1);
    assert!(matches!(cache.lookup(key(1)).await, Lookup::Build(_)));
    let Lookup::Build(late) = cache.lookup(key(257)).await else {
        panic!()
    };
    cache.clear();
    assert_eq!(late.publish("old".into()), Err(Reason::Dynamic));
    assert_eq!(cache.stats().entries, 0);
    let Lookup::Build(leader) = cache.lookup(key(0)).await else {
        panic!()
    };
    assert!(matches!(
        cache.lookup(key(0)).await,
        Lookup::Bypass(Reason::Timeout)
    ));
    let (cancelled, _) = tokio::join!(cache.lookup(key(0)), async {
        tokio::task::yield_now().await;
        drop(leader)
    });
    assert!(matches!(cancelled, Lookup::Bypass(Reason::Error)));
    let Lookup::Build(large) = cache.lookup(key(0)).await else {
        panic!()
    };
    assert_eq!(
        large.publish("x".repeat(524289).into()),
        Err(Reason::Capacity)
    );
    let html: Arc<str> = "x".repeat(524288).into();
    for i in 0..65 {
        let Lookup::Build(leader) = cache.lookup(key(i)).await else {
            panic!()
        };
        leader.publish(html.clone()).unwrap();
    }
    assert_eq!(cache.stats().entries, 64);
    assert_eq!(cache.stats().payload_bytes, 32 * 1024 * 1024);
    let old = key(64);
    SiteCacheEpoch::global().bump();
    assert!(matches!(
        cache.lookup(old).await,
        Lookup::Bypass(Reason::Dynamic)
    ));
    assert_eq!(cache.stats().entries, 0);
    let mut pending = Vec::new();
    for i in 0..32 {
        pending.push(cache.lookup(key(i)).await);
    }
    assert!(matches!(
        cache.lookup(key(33)).await,
        Lookup::Bypass(Reason::Capacity)
    ));
    drop(pending);
    assert!(matches!(cache.lookup(key(33)).await, Lookup::Build(_)));
}
