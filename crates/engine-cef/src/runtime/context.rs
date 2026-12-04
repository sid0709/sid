use std::{cell::RefCell, io, path::Path, sync::Arc};

use cef::{
    CefString, RequestContext, RequestContextSettings, request_context_create_context,
    request_context_get_global_context,
};

use crate::{downloads::Downloads, scheme::SchemeRoutes};

pub(super) struct ContextGroup {
    settings: Option<RequestContextSettings>,
    context: RefCell<Option<RequestContext>>,
    pub(super) routes: Arc<SchemeRoutes>,
    pub(super) downloads: Downloads,
}

impl ContextGroup {
    pub(super) fn new(settings: Option<RequestContextSettings>) -> Self {
        Self {
            settings,
            context: RefCell::new(None),
            routes: Arc::new(SchemeRoutes::default()),
            downloads: Downloads::default(),
        }
    }

    pub(super) fn persistent(path: &Path) -> io::Result<Self> {
        std::fs::create_dir_all(path)?;
        let path = path
            .to_str()
            .ok_or_else(|| io::Error::other("CEF needs a Unicode profile path"))?;
        Ok(Self::new(Some(RequestContextSettings {
            cache_path: CefString::from(path),
            persist_session_cookies: 1,
            ..Default::default()
        })))
    }

    pub(super) fn acquire(&self) -> io::Result<(RequestContext, bool)> {
        let mut stored = self.context.borrow_mut();
        if let Some(context) = &*stored {
            return Ok((context.clone(), false));
        }
        let context = match &self.settings {
            Some(settings) => request_context_create_context(Some(settings), None),
            None => request_context_get_global_context(),
        }
        .ok_or_else(|| io::Error::other("CEF could not create the profile context"))?;
        self.routes.register(&context)?;
        *stored = Some(context.clone());
        Ok((context, true))
    }
}

impl Drop for ContextGroup {
    fn drop(&mut self) {
        if let Some(context) = self.context.get_mut().take() {
            SchemeRoutes::unregister(&context);
        }
    }
}
