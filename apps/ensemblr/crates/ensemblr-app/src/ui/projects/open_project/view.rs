//! The open-project dialog: choosing a Location, cloning and the repositories list.

use super::*;

impl OpenProjectDialog {
    /// Asks for another Location.
    pub(super) fn choose_location(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let picked = crate::state::folders::pick(
            &self.app,
            self.env,
            crate::state::folders::Pick::folder_on(words::LOCATION.get()),
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Some(path) = picked
                .await
                .and_then(|picked| picked.paths.into_iter().next())
            else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.location = Some(path);
                cx.notify();
            });
        })
        .detach();
    }

    /// A click on row `at`: one selects it, a double click clones it, as
    /// Enter and the Clone button do.
    pub(in crate::ui::projects) fn pick(
        &mut self,
        at: usize,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = at;
        self.picked = true;
        cx.notify();
        if clicks >= 2 {
            dialog::submit(window, cx);
        }
    }

    /// Clones the selected repository, its log shown as it runs, then opens
    /// the Project's first Workspace. Answers once the clone ends; a failure
    /// is its words.
    pub(in crate::ui::projects) fn clone_selected(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if self.scene_cloning {
            return cx.spawn(async move |_, _| std::future::pending().await);
        }
        let Some(repository) = self.target(self.selected) else {
            return Task::ready(Ok(false));
        };
        let env = self.env;
        let Some((client, io)) = crate::state::folders::link(&self.app, env, cx) else {
            return Task::ready(Err(failures::of(&ClientError::Disconnected).into()));
        };
        self.log.lines.clear();
        cx.notify();
        let location = self.location.clone();
        let mut feed = io.forward(move |sender| async move {
            let log = |line| {
                let _gone = sender.send(Cloned::Line(line));
            };
            let done = match repository {
                Operand::Typed(text) => client.clone_project_logged(text, location, log).await,
                Operand::Hosted { host, path } => {
                    client
                        .clone_hosted_project_logged(host, path, location, log)
                        .await
                }
            };
            let _gone = sender.send(Cloned::Done(done));
        });
        let (app, handle) = (self.app.clone(), window.window_handle());
        cx.spawn(async move |this, cx| {
            while let Some(cloned) = feed.recv().await {
                match cloned {
                    Cloned::Line(line) => {
                        let _gone = this.update(cx, |this, cx| this.log.push(line, cx));
                    }
                    Cloned::Done(done) => {
                        let project = done.map_err(|error| failures::of(&error))?;
                        let _closed = handle.update(cx, |_, window, cx| {
                            crate::state::folders::open_first_workspace(
                                &app,
                                env,
                                project.id,
                                window.window_handle(),
                                cx,
                            );
                        });
                        return Ok(true);
                    }
                }
            }
            Ok(false)
        })
    }

    /// Clones on `env` instead: its `gh` and `glab` list the repositories,
    /// and the Location is a folder there.
    pub(super) fn switch_env(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if crate::ui::folder_browser::move_to(&mut self.env, env, dialog::working(cx.entity_id())) {
            self.location = None;
            self.listings.clear();
            self.failed = None;
            self.picked = false;
            self.discover(cx);
            self.refilter(cx);
        }
    }

    /// Asks the daemon of the Environment picked which forge hosts it is
    /// signed in to, then lists them: this computer's sign-ins say nothing
    /// about another Environment's.
    pub(super) fn discover(&mut self, cx: &mut Context<'_, Self>) {
        self.follow = None;
        self.discovering = false;
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            self.load(cx);
            return;
        };
        let env = self.env;
        self.discovering = true;
        let mut feed = follow_setup(&io, client);
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(answer) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.discovered(env, answer, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
    }

    /// Takes the sign-ins `env` reported and lists their repositories; an
    /// answer for an Environment no longer picked is dropped.
    pub(super) fn discovered(
        &mut self,
        env: EnvironmentId,
        answer: Result<SetupReport, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if env != self.env {
            return;
        }
        match answer {
            Ok(report) if !settled(&report) => {
                self.discovering = true;
                self.refilter(cx);
            }
            Ok(report) => {
                self.discovering = false;
                self.failed = None;
                self.listings = loading(sources(Some(&report)));
                self.refilter(cx);
                self.load(cx);
            }
            Err(error) => {
                self.discovering = false;
                let why = failures::of(&error);
                for listing in &mut self.listings {
                    listing.repositories = Loaded::Failed(why.clone());
                }
                self.failed = Some(why);
                self.refilter(cx);
            }
        }
    }

    /// The choice of Environment to clone on, when there is one.
    pub(super) fn environment_field(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let this = cx.entity().downgrade();
        super::super::environment_field(
            &self.app,
            "open-env",
            self.env,
            move |env, cx| {
                let _gone = this.update(cx, |this, cx| this.switch_env(env, cx));
            },
            cx,
        )
    }

    /// What the list says when it has no row: why, in one calm line.
    pub(super) fn nothing(&self, cx: &App) -> AnyElement {
        let listings = &self.listings;
        if listings.is_empty() && self.discovering {
            return status(open_words::OPEN_LOADING.get(), cx);
        }
        if listings.is_empty() {
            return match &self.failed {
                Some(why) => empty_state(why.as_str(), cx),
                None => empty_state(open_words::OPEN_SIGNED_OUT.get(), cx),
            };
        }
        if listings
            .iter()
            .any(|listing| matches!(listing.repositories, Loaded::Loading))
        {
            return status(open_words::OPEN_LOADING.get(), cx);
        }
        let why = listings
            .iter()
            .map(|listing| match &listing.repositories {
                Loaded::Failed(why) => Some(why.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .and_then(|all| all.first().copied());
        match why {
            Some(why) => empty_state(why, cx),
            None => empty_state(open_words::OPEN_NO_RESULTS.get(), cx),
        }
    }

    /// The list's box: the rows, or one line saying why there are none.
    pub(super) fn list(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let shown = Rc::clone(&self.shown);
        let count = shown.len();
        let log = if self.log.lines.is_empty() {
            0.
        } else {
            LOG_HEIGHT
        };
        let fits = ((window.viewport_size().height.as_f32() - 460. - log) / ROW)
            .floor()
            .clamp(2., VISIBLE);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole count between 2 and VISIBLE"
        )]
        let list_height = ensemblr_ui::result_list::list_height(count, ROW, fits as usize);
        let typed = self.typed();
        let (selected, cloning) = (self.selected, dialog::working(cx.entity_id()));
        let app = self.app.clone();
        let this = cx.entity().downgrade();
        let body = if !self.online(cx) {
            empty_state(words::RECENT_OFFLINE.get(), cx)
        } else if count == 0 {
            self.nothing(cx)
        } else {
            div()
                .relative()
                .child(
                    uniform_list("open-repositories", count, move |range, _, cx| {
                        range
                            .filter_map(|at| Some((at, shown.get(at)?.clone())))
                            .map(|(at, entry)| {
                                let this = this.clone();
                                let row = match (&entry, &typed) {
                                    (Entry::Listed { source, repository }, _) => {
                                        repository_row(&app, source, repository, cx)
                                    }
                                    (Entry::Address, Some(typed)) => address_row(typed, cx),
                                    (Entry::Address, None) => div().into_any_element(),
                                };
                                div()
                                    .id(SharedString::from(format!("open-repository-{at}")))
                                    .h(px(ROW))
                                    .px_2()
                                    .rounded(cx.theme().radius)
                                    .when(at == selected, |row| row.bg(Fill::Selected.color(cx)))
                                    .when(at != selected && !cloning, |row| {
                                        row.hover(|row| row.bg(Fill::Hover.color(cx)))
                                    })
                                    .when(!cloning, |row| {
                                        row.cursor_pointer().on_click(move |click, window, cx| {
                                            let clicks = click.click_count();
                                            let _gone = this.update(cx, |this, cx| {
                                                this.pick(at, clicks, window, cx);
                                            });
                                        })
                                    })
                                    .child(row)
                                    .into_any_element()
                            })
                            .collect()
                    })
                    .h(list_height)
                    .track_scroll(&self.scroll),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element()
        };
        div()
            .w_full()
            .p_1()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .when(cloning, |list| list.opacity(0.5))
            .child(body)
            .into_any_element()
    }
}
