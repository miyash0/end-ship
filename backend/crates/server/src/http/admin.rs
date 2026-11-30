use std::sync::Arc;

use es_core::ModSource;

use crate::App;

pub fn admin_router<S: ModSource + 'static>(app: Arc<App<S>>) -> axum::Router {
    axum::Router::new().with_state(app)
}
