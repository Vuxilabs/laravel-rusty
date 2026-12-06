use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia};

use crate::middleware::HandleInertiaRequests;
use crate::routes;

laravel::db::migrations!(fn migrations = "server/database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
        .with_views(|views, _| {
            views.namespace("frontend", "app/views");
        })
}

pub fn create() -> Application {
    configure().create()
}
