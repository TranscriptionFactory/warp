use std::cell::Cell;
use std::rc::Rc;

use pathfinder_geometry::vector::Vector2F;
use warp_core::ui::appearance::Appearance;
use warpui::assets::asset_cache::AssetSource;
use warpui::elements::new_scrollable::{
    ClippedAxisConfiguration, DualAxisConfig, ScrollableAppearance,
};
use warpui::elements::{
    Align, CacheOption, ClippedScrollStateHandle, ConstrainedBox, DispatchEventResult,
    EventHandler, Image, NewScrollable, Point, ScrollbarWidth,
};
use warpui::event::DispatchedEvent;
use warpui::prelude::*;
use warpui::units::IntoPixels;
use warpui::{AfterLayoutContext, LayoutContext, PaintContext, SizeConstraint};

use crate::{Component, Options as _, button};

/// Called with the event context when the image itself is clicked.
pub type ImageClickHandler = Rc<dyn Fn(&mut EventContext)>;

#[derive(Clone)]
pub struct ViewportState {
    zoom: Rc<Cell<f32>>,
    viewport_size: Rc<Cell<Vector2F>>,
    fitted_size: Rc<Cell<Vector2F>>,
    horizontal: ClippedScrollStateHandle,
    vertical: ClippedScrollStateHandle,
}

impl Default for ViewportState {
    fn default() -> Self {
        Self {
            zoom: Rc::new(Cell::new(1.)),
            viewport_size: Rc::new(Cell::new(Vector2F::zero())),
            fitted_size: Rc::new(Cell::new(Vector2F::zero())),
            horizontal: ClippedScrollStateHandle::default(),
            vertical: ClippedScrollStateHandle::default(),
        }
    }
}

impl ViewportState {
    pub fn reset(&self) {
        self.zoom.set(1.);
        self.horizontal.scroll_to(0.into_pixels());
        self.vertical.scroll_to(0.into_pixels());
    }

    pub fn zoom_by(&self, factor: f32) {
        let old_zoom = self.zoom.get();
        let zoom = (old_zoom * factor).clamp(1., 32.);
        let viewport = self.viewport_size.get();
        let old_size = self.fitted_size.get() * old_zoom;
        let new_size = self.fitted_size.get() * zoom;
        let scroll = Vector2F::new(
            self.horizontal.scroll_start().as_f32(),
            self.vertical.scroll_start().as_f32(),
        );
        let old_padding = (viewport - old_size).max(Vector2F::zero()) / 2.;
        let new_padding = (viewport - new_size).max(Vector2F::zero()) / 2.;
        let center = scroll + viewport / 2. - old_padding;
        let new_scroll = (center * (zoom / old_zoom) + new_padding - viewport / 2.)
            .max(Vector2F::zero())
            .min((new_size - viewport).max(Vector2F::zero()));
        self.horizontal.scroll_to(new_scroll.x().into_pixels());
        self.vertical.scroll_to(new_scroll.y().into_pixels());
        self.zoom.set(zoom);
    }
}

pub struct ImageViewport {
    source: AssetSource,
    native_size: Vector2F,
    state: ViewportState,
    nonactive_scrollbar_thumb_background: Fill,
    active_scrollbar_thumb_background: Fill,
    scrollbar_track_background: Fill,
    on_image_click: Option<ImageClickHandler>,
    child: Option<Box<dyn Element>>,
}

impl ImageViewport {
    pub fn new(
        appearance: &Appearance,
        source: AssetSource,
        native_size: Vector2F,
        state: ViewportState,
    ) -> Self {
        let theme = appearance.theme();
        Self {
            source,
            native_size,
            state,
            nonactive_scrollbar_thumb_background: theme.nonactive_ui_detail().into(),
            active_scrollbar_thumb_background: theme.active_ui_detail().into(),
            // An opaque track keeps theme-colored thumbs visible over arbitrary image backgrounds.
            scrollbar_track_background: theme.surface_2().into(),
            on_image_click: None,
            child: None,
        }
    }

    /// Runs `handler` on a left click on the image. The click never propagates further.
    pub fn on_image_click(mut self, handler: ImageClickHandler) -> Self {
        self.on_image_click = Some(handler);
        self
    }
}

/// The minus, Fit and plus buttons that drive a [`ViewportState`].
#[derive(Default)]
pub struct ZoomControls {
    zoom_in_button: button::Button,
    zoom_out_button: button::Button,
    fit_button: button::Button,
}

impl ZoomControls {
    pub fn render(&self, appearance: &Appearance, viewport: &ViewportState) -> Box<dyn Element> {
        let mut controls = Flex::row().with_spacing(8.);
        for (button, label, factor) in [
            (&self.zoom_out_button, "−", Some(0.8)),
            (&self.fit_button, "Fit", None),
            (&self.zoom_in_button, "+", Some(1.25)),
        ] {
            let viewport = viewport.clone();
            controls.add_child(button.render(
                appearance,
                button::Params {
                    content: button::Content::Label(label.into()),
                    theme: &button::themes::Secondary,
                    options: button::Options {
                        on_click: Some(Box::new(move |ctx, _, _| {
                            if let Some(factor) = factor {
                                viewport.zoom_by(factor);
                            } else {
                                viewport.reset();
                            }
                            ctx.notify();
                        })),
                        ..button::Options::default(appearance)
                    },
                },
            ));
        }
        controls.finish()
    }
}

impl Element for ImageViewport {
    fn layout(
        &mut self,
        constraint: SizeConstraint,
        ctx: &mut LayoutContext,
        app: &AppContext,
    ) -> Vector2F {
        let viewport_size = constraint.max;
        let fit = (viewport_size.x() / self.native_size.x())
            .min(viewport_size.y() / self.native_size.y())
            .min(1.);
        let image_size = self.native_size * fit * self.state.zoom.get();
        self.state.viewport_size.set(viewport_size);
        self.state.fitted_size.set(self.native_size * fit);
        let image = ConstrainedBox::new(
            Image::new(self.source.clone(), CacheOption::Original)
                .contain()
                .finish(),
        )
        .with_width(image_size.x())
        .with_height(image_size.y())
        .finish();
        let on_image_click = self.on_image_click.clone();
        let image = EventHandler::new(image)
            .on_left_mouse_down(move |ctx, _, _| {
                if let Some(on_image_click) = &on_image_click {
                    on_image_click(ctx);
                }
                DispatchEventResult::StopPropagation
            })
            .finish();
        let state = self.state.clone();
        let image = EventHandler::new(
            ConstrainedBox::new(Align::new(image).finish())
                .with_width(image_size.x().max(viewport_size.x()))
                .with_height(image_size.y().max(viewport_size.y()))
                .finish(),
        )
        .on_scroll_wheel(move |ctx, _, delta, modifiers| {
            if modifiers.ctrl {
                state.zoom_by((delta.y() * 0.05).exp());
                ctx.notify();
                DispatchEventResult::StopPropagation
            } else {
                DispatchEventResult::PropagateToParent
            }
        })
        .finish();
        let mut child = NewScrollable::horizontal_and_vertical(
            DualAxisConfig::Clipped {
                horizontal: ClippedAxisConfiguration {
                    handle: self.state.horizontal.clone(),
                    ..Default::default()
                },
                vertical: ClippedAxisConfiguration {
                    handle: self.state.vertical.clone(),
                    ..Default::default()
                },
                child: image,
            },
            self.nonactive_scrollbar_thumb_background,
            self.active_scrollbar_thumb_background,
            self.scrollbar_track_background,
        )
        .with_horizontal_scrollbar(ScrollableAppearance::new(ScrollbarWidth::Auto, true))
        .with_vertical_scrollbar(ScrollableAppearance::new(ScrollbarWidth::Auto, true));
        let size = child.layout(constraint, ctx, app);
        self.child = Some(child.finish());
        size
    }

    fn after_layout(&mut self, ctx: &mut AfterLayoutContext, app: &AppContext) {
        self.child.as_mut().unwrap().after_layout(ctx, app);
    }

    fn paint(&mut self, origin: Vector2F, ctx: &mut PaintContext, app: &AppContext) {
        self.child.as_mut().unwrap().paint(origin, ctx, app);
    }

    fn size(&self) -> Option<Vector2F> {
        self.child.as_ref().and_then(|child| child.size())
    }

    fn origin(&self) -> Option<Point> {
        self.child.as_ref().and_then(|child| child.origin())
    }

    fn dispatch_event(
        &mut self,
        event: &DispatchedEvent,
        ctx: &mut EventContext,
        app: &AppContext,
    ) -> bool {
        self.child.as_mut().unwrap().dispatch_event(event, ctx, app)
    }
}

#[cfg(test)]
#[path = "viewport_tests.rs"]
mod tests;
