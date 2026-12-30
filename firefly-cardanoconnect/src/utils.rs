use std::{fmt::Debug, future::Future};

use anyhow::bail;
use futures::future::{BoxFuture, FutureExt as _};
use pallas_primitives::{conway, dijkstra};
use tokio::sync::Mutex;

#[macro_export]
macro_rules! strong_id {
    ($Outer:ident, $Inner:ty) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
        pub struct $Outer($Inner);
        impl std::fmt::Display for $Outer {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
        impl From<$Inner> for $Outer {
            fn from(value: $Inner) -> Self {
                Self(value)
            }
        }
        impl From<$Outer> for $Inner {
            fn from(value: $Outer) -> Self {
                value.0
            }
        }
    };
}

pub struct LazyInit<T> {
    factory: Mutex<Option<BoxFuture<'static, T>>>,
    value: Option<T>,
}

impl<T: Debug> Debug for LazyInit<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LazyInit")
            .field("value", &self.value)
            .finish()
    }
}

impl<T> LazyInit<T> {
    pub fn new<F: Future<Output = T> + Send + 'static>(fut: F) -> Self {
        Self {
            factory: Mutex::new(Some(fut.boxed())),
            value: None,
        }
    }
    pub fn initialized(&self) -> bool {
        self.value.is_some()
    }
    pub async fn get(&mut self) -> &mut T {
        if self.value.is_none() {
            let mut lock = self.factory.lock().await;
            let Some(fut) = lock.as_mut() else {
                panic!("already resolved");
            };
            let value = fut.await;
            self.value = Some(value);
            lock.take();
        }
        self.value.as_mut().unwrap()
    }
    pub fn try_get(&mut self) -> Option<&mut T> {
        self.value.as_mut()
    }
}

#[allow(clippy::large_enum_variant)]
pub enum NewTx<'b> {
    Conway(conway::Tx<'b>),
    Dijkstra(dijkstra::Tx<'b>),
}

impl<'b> NewTx<'b> {
    pub fn decode_for_era(bytes: &'b [u8], era: u16) -> anyhow::Result<Self> {
        if era == 6 {
            Ok(Self::Conway(minicbor::decode(bytes)?))
        } else if era == 7 {
            Ok(Self::Dijkstra(minicbor::decode(bytes)?))
        } else {
            bail!("unsupported era {era}");
        }
    }

    pub fn era(&self) -> u16 {
        match self {
            Self::Conway(_) => 6,
            Self::Dijkstra(_) => 7,
        }
    }
}

impl<'b> minicbor::Encode<()> for NewTx<'b> {
    fn encode<W: minicbor::encode::Write>(
        &self,
        e: &mut minicbor::Encoder<W>,
        ctx: &mut (),
    ) -> Result<(), minicbor::encode::Error<W::Error>> {
        match self {
            Self::Conway(tx) => tx.encode(e, ctx),
            Self::Dijkstra(tx) => tx.encode(e, ctx),
        }
    }
}
