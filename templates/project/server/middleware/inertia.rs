use laravel::inertia::{self, RootPage};
use laravel::view::Html;

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("frontend::app").render()
    }
}
