//! The first stamp check and the second attempt are deliberately outside
//! the retry decision. A stale queued target must never follow a newer one.
use super::{Failure, Key, check_stamp};
use std::future::Future;

pub(super) async fn run<A, V>(
    key: Key,
    stamp: (u64, i64, u64),
    attempt: impl Fn(Key) -> A,
    revalidate: impl FnOnce(Key) -> V,
) -> Result<bool, Failure>
where
    A: Future<Output = Result<bool, Failure>>,
    V: Future<Output = Result<Key, Failure>>,
{
    check_stamp(&key, stamp)?;
    match attempt(key.clone()).await {
        Err(error) if error.retryable => attempt(revalidate(key).await?).await,
        outcome => outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Reason, changed};
    use super::*;
    use std::cell::Cell;
    use tokio::sync::Barrier;

    fn key(generation: i64) -> Key {
        Key {
            epoch: 1,
            generation,
            maintenance: 2,
            path: "/".into(),
            target: "index".into(),
            locale: "en".into(),
            theme: "starter".into(),
            origin: "http://localhost".into(),
        }
    }

    #[tokio::test]
    async fn change_before_publish_retries_only_the_rendered_target() {
        let barrier = Barrier::new(2);
        let generation = Cell::new(3);
        let renders = Cell::new(0);
        let stored = Cell::new(None);
        let render = |k: Key| {
            let (barrier, generation, renders, stored) = (&barrier, &generation, &renders, &stored);
            async move {
                renders.set(renders.get() + 1);
                if renders.get() == 1 {
                    barrier.wait().await;
                    barrier.wait().await;
                }
                if k.generation != generation.get() {
                    return Err(Failure {
                        retryable: true,
                        ..changed()
                    });
                }
                stored.set(Some(k.generation));
                Ok(false)
            }
        };
        let write = async {
            barrier.wait().await;
            generation.set(4);
            barrier.wait().await;
        };
        let stamp = (1, 3, 2);
        let (home, ()) = tokio::join!(
            run(key(3), stamp, render, |_| async {
                Ok(key(generation.get()))
            }),
            write
        );
        assert!(!home.unwrap());
        let updated = run(
            Key {
                path: "/updated".into(),
                ..key(4)
            },
            stamp,
            render,
            |_| async { panic!("stale") },
        )
        .await;
        assert_eq!(updated.unwrap_err().detail, Some("generation_changed"));
        assert_eq!(renders.get(), 2);
        assert_eq!(stored.get(), Some(4));
    }

    #[tokio::test]
    async fn bounded_and_no_retry_on_content_or_revalidation_failure() {
        for (retryable, valid, expected) in [(false, true, 1), (true, false, 1), (true, true, 2)] {
            let calls = Cell::new(0);
            let result = run(
                key(3),
                (1, 3, 2),
                |_| async {
                    calls.set(calls.get() + 1);
                    Err(Failure {
                        retryable,
                        ..changed()
                    })
                },
                |_| async {
                    assert!(retryable);
                    if valid {
                        Ok(key(4))
                    } else {
                        Err(Reason::Dynamic.into())
                    }
                },
            )
            .await;
            assert!(result.is_err());
            assert_eq!(calls.get(), expected);
        }
    }
    #[test]
    fn stale_second_target_is_not_a_render_retry() {
        let key = Key {
            epoch: 1,
            generation: 3,
            maintenance: 4,
            path: "/updated".into(),
            origin: String::new(),
            locale: String::new(),
            theme: String::new(),
            target: String::new(),
        };
        assert!(check_stamp(&key, (1, 3, 4)).is_ok());
        assert_eq!(
            check_stamp(&key, (1, 2, 4)).unwrap_err().detail,
            Some("generation_changed")
        );
        for stamp in [(0, 2, 4), (1, 2, 3)] {
            assert!(check_stamp(&key, stamp).unwrap_err().detail.is_none());
        }
    }
}
