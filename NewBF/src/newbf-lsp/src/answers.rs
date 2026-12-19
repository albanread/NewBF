//! What the editor asks of a program.

use std::rc::Rc;
use std::time::Duration;

use newbf_sema::ask::{At, Calls, Change, Offer, Reading, Ref, Sig, Symbol, Told, What, changed, corlib, is_type, outline};

mod fixes;

use crate::edit;
use crate::json::{Json, map};
use crate::lines::Lines;
use crate::matching::score;
use crate::scan::Kind;
use crate::store::{File, Key, Snap, byte, range, real, uri_of};
use crate::{NO_METHOD, No, REFUSED, Server};

/// How many names are offered at most, and found in the workspace.
const MOST: usize = 200;

/// A file of a program, and a place in it.
struct Here {
    snap: Rc<Snap>,
    file: usize,
    at: u32,
}

impl Here {
    fn file(&self) -> &File {
        &self.snap.files[self.file]
    }

    /// The name here.
    fn name<'a>(&self, read: &'a Reading) -> Option<&'a Ref> {
        read.names[self.file].iter().filter(|r| r.lo <= self.at && self.at <= r.hi).max_by_key(|r| r.lo)
    }
}

/// What is in a file: one of a program, or the corlib's.
enum Where {
    Own(Here),
    Lib(usize, u32),
}

impl Server {
    pub(crate) fn answer(&mut self, method: &str, params: &Json) -> Result<Json, No> {
        match method {
            "textDocument/hover" => Ok(self.hover(params)),
            "textDocument/definition" | "textDocument/declaration" => Ok(self.definition(params)),
            "textDocument/references" => Ok(self.references(params)),
            "textDocument/documentHighlight" => Ok(self.highlight(params)),
            "textDocument/completion" => Ok(self.completion(params)),
            "completionItem/resolve" => Ok(self.resolve(params)),
            "textDocument/signatureHelp" => Ok(self.signature(params)),
            "textDocument/documentSymbol" => Ok(self.symbols(params)),
            "workspace/symbol" => Ok(self.find(params)),
            "textDocument/semanticTokens/full" => Ok(self.colours(params)),
            "textDocument/codeAction" => Ok(self.actions(params)),
            "textDocument/prepareRename" => self.may_rename(params),
            "textDocument/rename" => self.rename(params),
            _ => Err((NO_METHOD, format!("no `{method}` here"))),
        }
    }

    fn place(&mut self, params: &Json) -> Option<Where> {
        let name = self.store.name(params.at("textDocument").at("uri").str()?);
        let position = params.at("position");
        if let Some(i) = crate::corlib::file(&name) {
            let src = &corlib()[i].src;
            return Some(Where::Lib(i, byte(&Lines::of(src), src, position)));
        }
        let key = self.store.key(&name);
        let snap = self.store.snap(&key);
        let file = snap.place(&name)?;
        let at = snap.files[file].byte(position);
        Some(Where::Own(Here { snap, file, at }))
    }

    fn own(&mut self, params: &Json) -> Option<Here> {
        match self.place(params)? {
            Where::Own(h) => Some(h),
            Where::Lib(..) => None,
        }
    }

    /// What the name at a place is; and where, as the editor has it.
    fn about(&mut self, params: &Json) -> Option<(Told, Json, Option<Rc<Snap>>)> {
        match self.place(params)? {
            Where::Own(h) => {
                let t = h.snap.ask(|p| p.told(p.number(h.file), h.at))?;
                let range = h.file().range(t.lo, t.hi);
                Some((t, range, Some(h.snap)))
            }
            Where::Lib(i, at) => {
                let t = newbf_sema::ask::told_in_corlib(i, at)?;
                let src = &corlib()[i].src;
                let range = range(&Lines::of(src), src, t.lo, t.hi);
                Some((t, range, None))
            }
        }
    }

    fn hover(&mut self, params: &Json) -> Json {
        let Some((t, range, _)) = self.about(params) else { return Json::Null };
        let mut parts = Vec::new();
        let code = [t.text.as_str(), t.made.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        parts.push(if self.can.markdown { format!("```beef\n{code}\n```") } else { code });
        if !t.of.is_empty() {
            parts.push(if self.can.markdown { format!("*{}*", escaped(&t.of)) } else { t.of.clone() });
        }
        if !t.comment.is_empty() {
            parts.push(t.comment.clone());
        }
        let contents = map([("kind", self.kind().into()), ("value", parts.join("\n\n").into())]);
        map([("contents", contents), ("range", range)])
    }

    fn kind(&self) -> &'static str {
        if self.can.markdown { "markdown" } else { "plaintext" }
    }

    /// The place of a declaration.
    fn location(&self, snap: Option<&Snap>, at: At) -> Option<Json> {
        let one = |uri: String, range: Json| map([("uri", uri.into()), ("range", range)]);
        if let Some(t) = corlib().get(at.file as usize) {
            let path = crate::corlib::path(at.file as usize)?;
            return Some(one(uri_of(&path), range(&Lines::of(&t.src), &t.src, at.lo, at.hi)));
        }
        let f = &snap?.files[snap?.own(at)?];
        Some(one(self.store.uri(&f.text.name), f.range(at.lo, at.hi)))
    }

    fn definition(&mut self, params: &Json) -> Json {
        let found = match self.place(params) {
            Some(Where::Own(h)) => h.name(h.snap.reading()).and_then(|r| r.at).map(|at| (at, Some(h.snap.clone()))),
            _ => None,
        };
        // (A name that only one place's reading finds.)
        let found = found.or_else(|| self.about(params).and_then(|(t, _, snap)| Some((t.at?, snap))));
        found.and_then(|(at, snap)| self.location(snap.as_deref(), at)).unwrap_or(Json::Null)
    }

    /// Every name that means what the one here does: the file, and the name.
    fn same(&self, h: &Here) -> Vec<(usize, Ref)> {
        let read = h.snap.reading();
        let Some(at) = h.name(read).and_then(|r| r.at) else { return Vec::new() };
        let all = h.snap.ask(|p| p.family(at)).unwrap_or(vec![at]);
        let named = |r: &Ref| r.at.is_some_and(|a| all.contains(&a)) && !matches!(r.what, What::Keyword);
        read.names.iter().enumerate().flat_map(|(i, names)| names.iter().filter(|r| named(r)).map(move |r| (i, *r))).collect()
    }

    fn references(&mut self, params: &Json) -> Json {
        let Some(h) = self.own(params) else { return Json::Null };
        let with = !matches!(params.at("context").at("includeDeclaration"), Json::Bool(false));
        let same = self.same(&h);
        let there = |i: usize, r: &Ref| At { file: h.snap.ask(|p| p.number(i)), lo: r.lo, hi: r.hi };
        let mut out: Vec<Json> = Vec::new();
        for (i, r) in same.iter().filter(|(i, r)| with || r.at != Some(there(*i, r))) {
            out.extend(self.location(Some(&h.snap), there(*i, r)));
        }
        out.into()
    }

    fn highlight(&mut self, params: &Json) -> Json {
        let Some(h) = self.own(params) else { return Json::Null };
        let f = h.file();
        let one = |(_, r): &(usize, Ref)| {
            let kind = if written(&f.text.src, r, h.snap.ask(|p| p.number(h.file))) { 3u32 } else { 2 };
            map([("range", f.range(r.lo, r.hi)), ("kind", kind.into())])
        };
        self.same(&h).iter().filter(|(i, _)| *i == h.file).map(one).collect::<Vec<_>>().into()
    }

    fn completion(&mut self, params: &Json) -> Json {
        let Some(h) = self.own(params) else { return Json::Null };
        let f = h.file();
        if f.deep.is_some() {
            return Json::Null;
        }
        let src = &f.text.src;
        let Some(c) = edit::caret(src, f.text.unit.span.file.0, h.at) else { return Json::Null };
        let text = edit::whole(&f.text.name, f.text.unit.span.file.0, src, &c);
        let word = c.word.clone();
        let among = c.before.among(src);
        let found = h.snap.with(h.file, text).ask(|p| p.complete(h.file, c.lo, among, move |n| score(&word, n).is_some()));
        let Some(found) = found else { return Json::Null };
        let mut all: Vec<(i32, Offer)> = found.into_iter().filter_map(|o| Some((score(&c.word, &o.label)?, o))).collect();
        all.sort_by(|a, b| {
            let key = |x: &(i32, Offer)| (-x.0, x.1.far, matches!(x.1.what, What::Keyword));
            key(a).cmp(&key(b)).then_with(|| a.1.label.to_lowercase().cmp(&b.1.label.to_lowercase())).then_with(|| a.1.label.cmp(&b.1.label))
        });
        let more = all.len() > MOST;
        all.truncate(MOST);
        let turn = self.offered.0.wrapping_add(1);
        let range = f.range(c.lo, c.hi);
        let items = all.iter().enumerate().map(|(i, (_, o))| {
            let edit = map([("range", range.clone()), ("newText", o.label.as_str().into())]);
            let mut item = vec![("label", o.label.as_str().into()), ("kind", kind_of_offer(o.what).into())];
            if !o.detail.is_empty() {
                item.push(("detail", o.detail.as_str().into()));
            }
            item.extend([("sortText", format!("{i:04}").into()), ("filterText", o.label.as_str().into()), ("textEdit", edit)]);
            if !o.comment.is_empty() {
                item.push(("data", vec![turn.into(), i.into()].into()));
            }
            Json::Map(item.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
        });
        let items: Vec<Json> = items.collect();
        self.offered = (turn, all.into_iter().map(|(_, o)| o.comment).collect());
        map([("isIncomplete", more.into()), ("items", items.into())])
    }

    fn resolve(&mut self, item: &Json) -> Json {
        let data = item.at("data").list();
        let mut item = item.clone();
        if let [turn, i] = data
            && turn.num() == Some(self.offered.0)
            && let Some(comment) = i.num().and_then(|i| self.offered.1.get(i as usize))
            && let Json::Map(m) = &mut item
        {
            m.retain(|(k, _)| k != "documentation");
            m.push(("documentation".into(), map([("kind", self.kind().into()), ("value", comment.as_str().into())])));
        }
        item
    }

    fn signature(&mut self, params: &Json) -> Json {
        let Some(h) = self.own(params) else { return Json::Null };
        let f = h.file();
        let src = &f.text.src;
        let b = edit::opened(src, f.text.unit.span.file.0, h.at);
        if b.quiet || f.deep.is_some() {
            return Json::Null;
        }
        // The calls that this is in, the innermost first.
        let calls: Vec<_> = b.open.iter().rev().take_while(|o| o.kind != Kind::Brace).filter(|o| o.kind == Kind::Paren).copied().collect();
        if calls.is_empty() {
            return Json::Null;
        }
        // (An argument that is not there yet.)
        let (lo, hi) = newbf_sema::ask::word_at(src, h.at).unwrap_or((h.at, h.at));
        let before = src[..lo as usize].trim_end();
        let after = src[hi as usize..].trim_start();
        let empty = lo == hi && before.ends_with([',', '(', '.', ':']) && (after.is_empty() || after.starts_with([',', ')', ']', ';', '}']) || src[hi as usize..].trim_start_matches([' ', '\t']).starts_with(['\r', '\n']));
        let word = if empty { "nbcaret" } else { &src[lo as usize..hi as usize] };
        let text = edit::repaired(&f.text.name, f.text.unit.span.file.0, &src[..lo as usize], word, &src[hi as usize..], &b);
        let snap = h.snap.with(h.file, text);
        for o in calls {
            let found = snap.ask(|p| p.calls(h.file, o.at as u32));
            if let Some(found) = found.filter(|c| !c.all.is_empty()) {
                let named = src[o.from..h.at as usize].split_once(':').map(|(n, _)| n.trim().to_string());
                return self.sigs(&found, o.commas, named.filter(|n| n.chars().all(newbf_sema::ask::is_word)));
            }
        }
        Json::Null
    }

    fn sigs(&self, c: &Calls, arg: usize, named: Option<String>) -> Json {
        let takes = |s: &Sig| s.params.len() > arg || s.any;
        // The one that is meant, or the first that takes as many.
        let one = c.meant.filter(|m| takes(&c.all[*m]) || arg == 0).or_else(|| c.all.iter().position(takes)).or(c.meant).unwrap_or(0);
        let param = |s: &Sig| {
            let by_name = named.as_ref().and_then(|n| s.params.iter().position(|p| p.2 == *n));
            by_name.unwrap_or(if s.any { arg.min(s.params.len().saturating_sub(1)) } else { arg })
        };
        let all = c.all.iter().map(|s| {
            // (Places in the text are in the units of UTF-16.)
            let units = |at: usize| Json::from(s.text[..at].encode_utf16().count());
            let params: Vec<Json> = s.params.iter().map(|p| map([("label", vec![units(p.0), units(p.1)].into())])).collect();
            let mut m = vec![("label".to_string(), Json::from(s.text.as_str())), ("parameters".to_string(), params.into()), ("activeParameter".to_string(), param(s).into())];
            if !s.comment.is_empty() {
                m.push(("documentation".into(), map([("kind", self.kind().into()), ("value", s.comment.as_str().into())])));
            }
            Json::Map(m)
        });
        let all: Vec<Json> = all.collect();
        map([("signatures", all.into()), ("activeSignature", one.into()), ("activeParameter", param(&c.all[one]).into())])
    }

    fn symbols(&mut self, params: &Json) -> Json {
        let Some(uri) = params.at("textDocument").at("uri").str() else { return Json::Null };
        let name = self.store.name(uri);
        let (all, lines, src, snap);
        if let Some(i) = crate::corlib::file(&name) {
            (all, lines, src) = (outline(&corlib()[i]), Lines::of(&corlib()[i].src), corlib()[i].src.as_str());
        } else {
            let key = self.store.key(&name);
            snap = self.store.snap(&key);
            let Some(i) = snap.place(&name) else { return Json::Null };
            let f = &snap.files[i];
            (all, lines, src) = (outline(&f.text), f.lines.clone(), f.text.src.as_str());
        }
        if self.can.nested {
            return all.iter().map(|s| nested(s, &lines, src)).collect::<Vec<_>>().into();
        }
        let mut out = Vec::new();
        flat(&all, "", &mut |s, of| out.push(information(s, of, uri, range(&lines, src, s.lo, s.hi))));
        out.into()
    }

    fn find(&mut self, params: &Json) -> Json {
        let word = params.at("query").str().unwrap_or("").trim().to_string();
        // (And what the folders have, of which no file is open.)
        let mut keys = self.store.keys();
        for f in &self.folders {
            let key = Key::In(real(f));
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
        let mut out: Vec<(i32, String, Json)> = Vec::new();
        let mut seen: Vec<String> = Vec::new();
        for key in keys {
            let snap = self.store.snap(&key);
            for f in &snap.files {
                if seen.contains(&f.text.name) {
                    continue;
                }
                seen.push(f.text.name.clone());
                let uri = self.store.uri(&f.text.name);
                flat(&outline(&f.text), "", &mut |s, of| {
                    if let Some(n) = score(&word, &s.name) {
                        // (A type before what is in one.)
                        let n = n + if is_type(s.what) { 3 } else { 0 };
                        out.push((n, s.name.clone(), information(s, of, &uri, f.range(s.name_lo, s.name_hi))));
                    }
                });
            }
        }
        out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        out.truncate(MOST);
        out.into_iter().map(|o| o.2).collect::<Vec<_>>().into()
    }

    /// What each name is, for an editor that colours them.
    fn colours(&mut self, params: &Json) -> Json {
        let Some(h) = self.own(params) else { return Json::Null };
        let (f, me) = (h.file(), h.snap.ask(|p| p.number(h.file)));
        let mut out: Vec<Json> = Vec::new();
        let (mut line, mut unit) = (0, 0);
        for r in &h.snap.reading().names[h.file] {
            let Some(kind) = colour(r.what) else { continue };
            let (l, u) = f.lines.place(&f.text.src, r.lo);
            let (l2, end) = f.lines.place(&f.text.src, r.hi);
            if l2 != l || (l, u) < (line, unit) || end <= u {
                continue;
            }
            let own = r.at == Some(At { file: me, lo: r.lo, hi: r.hi });
            let from = if l == line { unit } else { 0 };
            out.extend([l - line, u - from, end - u, kind, u32::from(own)].map(Json::from));
            (line, unit) = (l, u);
        }
        map([("data", out.into())])
    }

    /// Writes what the type or the `switch` at `h` leaves out.
    fn left_out(&self, h: &Here) -> Option<Json> {
        let f = h.file();
        let src = &f.text.src;
        let me = h.snap.ask(|p| p.number(h.file));
        let left: Vec<_> = h.snap.reading().left.iter().filter(|l| l.at.file == me && l.at.lo <= h.at && h.at <= l.at.hi).collect();
        let first = left.first()?;
        let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
        let end = first.end as usize;
        let line = src[..end].rfind('\n').map_or(0, |i| i + 1);
        let before = &src[line..end];
        let alone = before.trim().is_empty();
        let start = &src[line..][..src[line..].len() - src[line..].trim_start_matches([' ', '\t']).len()];
        let step = if src.contains("\n\t") || !src.contains("\n    ") { "\t" } else { "    " };
        let step = if first.case { "" } else { step };
        let mut text = String::new();
        if !alone {
            text += nl;
        }
        for l in &left {
            let one = if l.case { format!("case {}:", l.text) } else { l.text.clone() };
            text += &format!("{start}{step}{one}{nl}");
        }
        if !alone {
            text += start;
        }
        let (from, to) = if alone { (line, line) } else { (line + before.trim_end().len(), end) };
        let edit = map([("range", f.range(from as u32, to as u32)), ("newText", text.into())]);
        let edits = Json::Map(vec![(self.store.uri(&f.text.name), vec![edit].into())]);
        let title = if first.case { "Write the cases that are missing" } else { "Write the members that are missing" };
        Some(map([("title", title.into()), ("kind", "quickfix".into()), ("edit", map([("changes", edits)]))]))
    }

    /// What can be put right: what is left out; what is used and not there;
    /// which of two types is meant; a `using` that nothing needs; and
    /// `using X;` for a type that is there and is not seen.
    fn actions(&mut self, params: &Json) -> Json {
        let here = map([("textDocument", params.at("textDocument").clone()), ("position", params.at("range").at("start").clone())]);
        let Some(h) = self.own(&here) else { return Json::Null };
        let f = h.file();
        let src = &f.text.src;
        // (A constructor that is not there is said at its arguments.)
        if let Some((a, b)) = fixes::made_at(src, h.at) {
            let made = self.made(&h, a, b);
            if !made.is_empty() {
                return made.into();
            }
        }
        let Some((lo, hi)) = newbf_sema::ask::word_at(src, h.at) else { return Json::List(Vec::new()) };
        let word = &src[lo as usize..hi as usize];
        if let Some(a) = self.left_out(&h) {
            return vec![a].into();
        }
        for found in [self.made(&h, lo, hi), self.which(&h, lo, hi)] {
            if !found.is_empty() {
                return found.into();
            }
        }
        if let Some(a) = self.unneeded(&h) {
            return vec![a].into();
        }
        let (read, me) = (h.snap.reading(), h.snap.ask(|p| p.number(h.file)));
        let wrong = read.faults.iter().any(|f| f.file == me && f.lo == lo && !f.warning);
        if src[..lo as usize].trim_end().ends_with('.') {
            return Json::List(Vec::new());
        }
        // (The corlib's types are seen without their `using` here, and not by
        // every compiler: that one is offered where nothing is wrong.)
        if !wrong && let Some(r) = read.names[h.file].iter().find(|r| r.lo == lo) {
            let own = |at: At| (0..h.snap.files.len()).any(|i| h.snap.ask(|p| p.number(i)) == at.file);
            if !is_type(r.what) || r.at.is_none_or(own) {
                return Json::List(Vec::new());
            }
        }
        let mut spaces: Vec<String> = Vec::new();
        for t in h.snap.files.iter().map(|f| &f.text).chain(corlib()) {
            // (One that no file has the word of need not be looked at.)
            if t.src.contains(word) {
                types_in(&outline(t), "", &mut |s, of| {
                    if s.name == word && !of.is_empty() && !spaces.iter().any(|s| s == of) {
                        spaces.push(of.to_string());
                    }
                });
            }
        }
        spaces.retain(|s| !src.contains(&format!("using {s};")));
        spaces.sort();
        // After the last `using`, or before all but what is said of the file.
        let last = src.lines().enumerate().filter(|(_, l)| l.starts_with("using ")).map(|(i, _)| i + 1).last();
        let line = last.unwrap_or_else(|| src.lines().take_while(|l| l.starts_with("//")).count());
        let end = if src.contains("\r\n") { "\r\n" } else { "\n" };
        let place = || map([("line", line.into()), ("character", 0u32.into())]);
        let uri = self.store.uri(&f.text.name);
        let one = |s: &String| {
            let edit = map([("range", map([("start", place()), ("end", place())])), ("newText", format!("using {s};{end}").into())]);
            let edits = Json::Map(vec![(uri.clone(), vec![edit].into())]);
            map([("title", format!("using {s};").into()), ("kind", "quickfix".into()), ("edit", map([("changes", edits)]))])
        };
        spaces.iter().map(one).collect::<Vec<_>>().into()
    }

    fn may_rename(&mut self, params: &Json) -> Result<Json, No> {
        let no = |why: String| (REFUSED, why);
        let h = match self.place(params) {
            Some(Where::Own(h)) => h,
            Some(Where::Lib(..)) => return Err(no("the corlib is not changed".into())),
            None => return Err(no("this file is of no program".into())),
        };
        let (lo, hi) = h.snap.ask(|p| p.may_rename(h.snap.reading(), h.file, h.at)).map_err(no)?;
        let f = h.file();
        Ok(map([("range", f.range(lo, hi)), ("placeholder", f.text.src[lo as usize..hi as usize].into())]))
    }

    /// What the check that makes the program says of it with the changes and
    /// not without: the checker may not know of each name what it is.
    fn breaks(&self, snap: &Rc<Snap>, changes: &[Change]) -> Option<String> {
        const WAIT: Duration = Duration::from_secs(4);
        let mut new: Option<Snap> = None;
        for (i, f) in snap.files.iter().enumerate().filter(|(i, _)| changes.iter().any(|c| c.file == *i)) {
            let src = changed(&f.text.src, changes.iter().filter(|c| c.file == i));
            let text = newbf_sema::ask::Text::read(f.text.name.clone(), src, f.text.unit.span.file.0);
            new = Some(new.as_ref().unwrap_or(snap).with(i, text));
        }
        let wrong = |s: &Snap| {
            let found = crate::whole::now(s.told(), WAIT).filter(|f| f.known)?;
            Some(found.mistakes.into_iter().filter(|m| !m.warning).map(|m| (m.file, m.line, m.message)).collect::<Vec<_>>())
        };
        let after = wrong(&new?)?;
        if after.is_empty() {
            return None;
        }
        let before = wrong(snap)?;
        (after.len() > before.len()).then(|| after.into_iter().find(|a| !before.contains(a)).map(|a| a.2))?
    }

    fn rename(&mut self, params: &Json) -> Result<Json, No> {
        self.may_rename(params)?;
        let Some(h) = self.own(params) else { return Ok(Json::Null) };
        let new = params.at("newName").str().unwrap_or("").trim();
        let changes = h.snap.ask(|p| p.rename(h.snap.reading(), h.file, h.at, new)).map_err(|why| (REFUSED, why))?;
        if let Some(why) = self.breaks(&h.snap, &changes) {
            return Err((REFUSED, format!("`{new}` cannot be the name: {why}")));
        }
        let mut files: Vec<(usize, Vec<Json>)> = Vec::new();
        for c in &changes {
            let one = map([("range", h.snap.files[c.file].range(c.lo, c.hi)), ("newText", c.text.as_str().into())]);
            match files.iter_mut().find(|f| f.0 == c.file) {
                Some(f) => f.1.push(one),
                None => files.push((c.file, vec![one])),
            }
        }
        let name = |i: usize| h.snap.files[i].text.name.as_str();
        if self.can.versions {
            let all = files.into_iter().map(|(i, edits)| {
                let version = self.store.docs.get(name(i)).map_or(Json::Null, |d| d.version.clone());
                map([("textDocument", map([("uri", self.store.uri(name(i)).into()), ("version", version)])), ("edits", edits.into())])
            });
            return Ok(map([("documentChanges", all.collect::<Vec<_>>().into())]));
        }
        let all = files.into_iter().map(|(i, edits)| (self.store.uri(name(i)), edits.into())).collect();
        Ok(map([("changes", Json::Map(all))]))
    }
}

/// `_` and `*` mean something in Markdown.
fn escaped(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '*' | '_' | '`' | '<' | '[') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Whether the name is given a value there.
fn written(src: &str, r: &Ref, file: u32) -> bool {
    if r.at == Some(At { file, lo: r.lo, hi: r.hi }) {
        return true;
    }
    let after = src[r.hi as usize..].trim_start();
    let before = src[..r.lo as usize].trim_end();
    let sets = ["=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", "??=", "++", "--"];
    let set = sets.iter().any(|s| after.starts_with(s)) && !after.starts_with("==") && !after.starts_with("=>");
    set || ["++", "--", "ref", "out"].iter().any(|s| before.ends_with(s))
}

/// What the numbers of [`Server::colours`] mean.
pub(crate) const COLOURS: [&str; 14] = [
    "namespace", "class", "struct", "enum", "interface", "type", "typeParameter", "property", "method", "macro", "parameter", "variable", "enumMember", "function",
];

fn colour(w: What) -> Option<u32> {
    Some(match w {
        What::Namespace => 0,
        What::Class => 1,
        What::Struct => 2,
        What::Enum => 3,
        What::Interface => 4,
        What::Delegate | What::Alias | What::Prim => 5,
        What::TypeParam => 6,
        What::Field | What::Const | What::Property => 7,
        What::Method | What::Constructor => 8,
        What::Mixin => 9,
        What::Param => 10,
        What::Local => 11,
        What::Case => 12,
        What::Inner => 13,
        What::Label | What::Keyword => return None,
    })
}

/// `CompletionItemKind`
fn kind_of_offer(w: What) -> u32 {
    match w {
        What::Method | What::Mixin => 2,
        What::Inner => 3,
        What::Constructor => 4,
        What::Field => 5,
        What::Param | What::Local | What::Label => 6,
        What::Class | What::Delegate | What::Alias => 7,
        What::Interface => 8,
        What::Namespace => 9,
        What::Property => 10,
        What::Enum => 13,
        What::Keyword | What::Prim => 14,
        What::Case => 20,
        What::Const => 21,
        What::Struct => 22,
        What::TypeParam => 25,
    }
}

/// `SymbolKind`
fn kind_of_symbol(w: What) -> u32 {
    match w {
        What::Namespace => 3,
        What::Class | What::Delegate | What::Alias => 5,
        What::Method | What::Mixin => 6,
        What::Property => 7,
        What::Field => 8,
        What::Constructor => 9,
        What::Enum => 10,
        What::Interface => 11,
        What::Inner => 12,
        What::Const => 14,
        What::Case => 22,
        What::Struct => 23,
        What::TypeParam => 26,
        _ => 13,
    }
}

fn nested(s: &Symbol, lines: &Lines, src: &str) -> Json {
    let inner: Vec<Json> = s.inner.iter().map(|i| nested(i, lines, src)).collect();
    let mut m = vec![("name".to_string(), Json::from(s.name.as_str()))];
    if !s.detail.is_empty() {
        m.push(("detail".into(), s.detail.as_str().into()));
    }
    m.push(("kind".into(), kind_of_symbol(s.what).into()));
    m.push(("range".into(), range(lines, src, s.lo, s.hi)));
    m.push(("selectionRange".into(), range(lines, src, s.name_lo, s.name_hi)));
    if !inner.is_empty() {
        m.push(("children".into(), inner.into()));
    }
    Json::Map(m)
}

/// The types of the namespaces, each with the name of its own.
fn types_in(all: &[Symbol], space: &str, out: &mut impl FnMut(&Symbol, &str)) {
    for s in all {
        if s.what == What::Namespace {
            types_in(&s.inner, &if space.is_empty() { s.name.clone() } else { format!("{space}.{}", s.name) }, out);
        } else if is_type(s.what) {
            out(s, space);
        }
    }
}

fn flat(all: &[Symbol], of: &str, out: &mut impl FnMut(&Symbol, &str)) {
    for s in all {
        out(s, of);
        let path = if of.is_empty() { s.name.clone() } else { format!("{of}.{}", s.name) };
        flat(&s.inner, &path, out);
    }
}

fn information(s: &Symbol, of: &str, uri: &str, range: Json) -> Json {
    let place = map([("uri", uri.into()), ("range", range)]);
    map([("name", s.name.as_str().into()), ("kind", kind_of_symbol(s.what).into()), ("location", place), ("containerName", of.into())])
}
