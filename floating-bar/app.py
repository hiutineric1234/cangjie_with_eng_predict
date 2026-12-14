"""
Cangjie Bar (倉頡頂欄) — Simple Windows Floating Top Input Bar (No Visual Keyboard)
  - Normal Cangjie 3 / Cangjie 5 input with live radical display & next-word prediction
  - English -> Traditional Chinese word prediction with Cangjie codes side-by-side
  - Chinese -> Cangjie reverse lookup (auto-detected whenever Chinese text is entered/pasted)
  - Direct Unicode typing into any active Windows app (Ctrl+Alt+Space to toggle)
"""

import os
import sys
import threading
import tkinter as tk
from typing import List, Optional, Tuple

from engine import (
    CangjieEngine,
    Candidate,
    DB_PATH,
    code_to_radicals,
    contains_cjk,
)
from win32_helper import (
    GlobalHotkeyThread,
    commit_text_to_window,
    enable_dpi_awareness,
    get_foreground_window,
)

# Color Palette (Sleek Dark Top Bar)
BG_MAIN = "#161822"
BG_SURFACE = "#212434"
BG_INPUT = "#10121a"
BG_CHIP = "#262a3d"
BG_CHIP_HOVER = "#343a54"
BG_ACCENT = "#3b82f6"
BG_ACCENT_DARK = "#1d4ed8"
BORDER_COLOR = "#31364d"
FG_PRIMARY = "#f1f5f9"
FG_SECONDARY = "#94a3b8"
FG_MUTED = "#64748b"
FG_CANGJIE = "#fbbf24"
FG_SUCCESS = "#4ade80"

FONT_FAMILY = "Microsoft JhengHei UI"


class CangjieBarApp:
    def __init__(self):
        enable_dpi_awareness()

        if not os.path.exists(DB_PATH):
            self._auto_build_db()

        self.engine = CangjieEngine(DB_PATH, version=3)

        self.root = tk.Tk()
        self.root.title("Cangjie Bar 倉頡頂欄")
        self.root.overrideredirect(True)
        self.root.attributes("-topmost", True)
        self.root.configure(bg=BORDER_COLOR)

        # App State
        self.mode = "cangjie"          # "cangjie" | "english"
        self.cj_version = 3            # 3 | 5
        self.output_mode = "word"      # "word" | "word_code" | "code"
        self.candidates: List[Candidate] = []
        self.lookup_items: List[Tuple[str, str, str]] = []
        self.is_phrase_prediction = False
        self.last_committed = ""
        self.page = 0
        self.page_size = 9

        # Window tracking
        self.visible = True
        self.target_hwnd = 0
        self.self_hwnd = 0
        self._drag_offset = (0, 0)
        self._online_req_id = 0

        self._build_ui()
        self._position_top_center()

        # Register own HWND after window realizes
        self.root.update_idletasks()
        self.self_hwnd = self._get_root_hwnd()

        # Start global hotkey (Ctrl+Alt+Space)
        self.hotkey = GlobalHotkeyThread(self._on_hotkey_from_thread)
        self.hotkey.start()

        # Background foreground window tracker so mouse clicks into the bar still know the target app
        self._poll_foreground_window()

        self.entry.focus_set()
        self._update_mode_styles()
        self._refresh_status("就緒 · Ctrl+Alt+Space 隨時顯示/隱藏 · Tab 切換 倉頡 / 英→中")

    def _auto_build_db(self):
        import build_db
        build_db.build()

    def _get_root_hwnd(self) -> int:
        try:
            # With overrideredirect(True), winfo_id() is the top-level Win32 HWND
            return int(self.root.winfo_id())
        except Exception:
            return 0

    def _position_top_center(self):
        bar_w = 820
        bar_h = 152
        screen_w = self.root.winfo_screenwidth()
        x = max(20, (screen_w - bar_w) // 2)
        y = 24
        self.root.geometry(f"{bar_w}x{bar_h}+{x}+{y}")

    def _build_ui(self):
        # Outer 1px border frame
        container = tk.Frame(self.root, bg=BG_MAIN, padx=12, pady=8)
        container.pack(fill="both", expand=True, padx=1, pady=1)

        # ---- Row 1: Header & Controls (Draggable) ----
        header = tk.Frame(container, bg=BG_MAIN)
        header.pack(fill="x", pady=(0, 6))
        header.bind("<ButtonPress-1>", self._start_drag)
        header.bind("<B1-Motion>", self._on_drag)

        grip = tk.Label(
            header,
            text="⋮⋮ 倉頡頂欄",
            bg=BG_MAIN,
            fg=FG_SECONDARY,
            font=(FONT_FAMILY, 9, "bold"),
            cursor="fleur",
        )
        grip.pack(side="left", padx=(0, 10))
        grip.bind("<ButtonPress-1>", self._start_drag)
        grip.bind("<B1-Motion>", self._on_drag)

        # Mode buttons
        self.btn_mode_cj = tk.Button(
            header,
            text="倉頡",
            command=lambda: self.set_mode("cangjie"),
            relief="flat",
            bd=0,
            padx=10,
            pady=2,
            cursor="hand2",
            font=(FONT_FAMILY, 9, "bold"),
        )
        self.btn_mode_cj.pack(side="left", padx=(0, 4))

        self.btn_mode_en = tk.Button(
            header,
            text="英 → 中",
            command=lambda: self.set_mode("english"),
            relief="flat",
            bd=0,
            padx=10,
            pady=2,
            cursor="hand2",
            font=(FONT_FAMILY, 9, "bold"),
        )
        self.btn_mode_en.pack(side="left", padx=(0, 10))

        # Cangjie version toggle
        self.btn_ver = tk.Button(
            header,
            text="倉頡三代",
            command=self.toggle_version,
            bg=BG_CHIP,
            fg=FG_CANGJIE,
            activebackground=BG_CHIP_HOVER,
            activeforeground=FG_CANGJIE,
            relief="flat",
            bd=0,
            padx=8,
            pady=2,
            cursor="hand2",
            font=(FONT_FAMILY, 9),
        )
        self.btn_ver.pack(side="left", padx=(0, 6))

        # Output mode toggle (commit Chinese word vs commit Cangjie code)
        self.btn_out = tk.Button(
            header,
            text="輸出: 中文字",
            command=self.toggle_output_mode,
            bg=BG_CHIP,
            fg=FG_PRIMARY,
            activebackground=BG_CHIP_HOVER,
            activeforeground=FG_PRIMARY,
            relief="flat",
            bd=0,
            padx=8,
            pady=2,
            cursor="hand2",
            font=(FONT_FAMILY, 9),
        )
        self.btn_out.pack(side="left", padx=(0, 6))

        # Online sentence translate button (for English mode)
        self.btn_online = tk.Button(
            header,
            text="線上翻譯 (Ctrl+T)",
            command=self.trigger_online_translate,
            bg=BG_CHIP,
            fg=FG_SECONDARY,
            activebackground=BG_CHIP_HOVER,
            activeforeground=FG_PRIMARY,
            relief="flat",
            bd=0,
            padx=8,
            pady=2,
            cursor="hand2",
            font=(FONT_FAMILY, 9),
        )
        self.btn_online.pack(side="left", padx=(0, 6))

        # Window action buttons (Right)
        btn_close = tk.Button(
            header,
            text="✕",
            command=self.quit_app,
            bg=BG_MAIN,
            fg=FG_MUTED,
            activebackground="#dc2626",
            activeforeground="#ffffff",
            relief="flat",
            bd=0,
            padx=7,
            pady=1,
            cursor="hand2",
            font=(FONT_FAMILY, 9, "bold"),
        )
        btn_close.pack(side="right")

        btn_hide = tk.Button(
            header,
            text="—",
            command=self.hide_bar,
            bg=BG_MAIN,
            fg=FG_MUTED,
            activebackground=BG_CHIP_HOVER,
            activeforeground=FG_PRIMARY,
            relief="flat",
            bd=0,
            padx=7,
            pady=1,
            cursor="hand2",
            font=(FONT_FAMILY, 9, "bold"),
        )
        btn_hide.pack(side="right", padx=(0, 4))

        # ---- Row 2: Input Box + Live Radical Preview ----
        input_row = tk.Frame(container, bg=BG_INPUT, highlightbackground=BORDER_COLOR, highlightthickness=1)
        input_row.pack(fill="x", pady=(0, 6))

        self.input_var = tk.StringVar()
        self.input_var.trace_add("write", self._on_input_change)

        self.entry = tk.Entry(
            input_row,
            textvariable=self.input_var,
            bg=BG_INPUT,
            fg=FG_PRIMARY,
            insertbackground=FG_PRIMARY,
            relief="flat",
            bd=0,
            font=(FONT_FAMILY, 13),
        )
        self.entry.pack(side="left", fill="x", expand=True, padx=(10, 6), pady=6)

        self.radical_lbl = tk.Label(
            input_row,
            text="",
            bg=BG_INPUT,
            fg=FG_CANGJIE,
            font=(FONT_FAMILY, 12, "bold"),
        )
        self.radical_lbl.pack(side="left", padx=(4, 8))

        btn_clear = tk.Button(
            input_row,
            text="清除",
            command=self.clear_input,
            bg=BG_INPUT,
            fg=FG_MUTED,
            activebackground=BG_CHIP,
            activeforeground=FG_PRIMARY,
            relief="flat",
            bd=0,
            padx=8,
            cursor="hand2",
            font=(FONT_FAMILY, 9),
        )
        btn_clear.pack(side="right", padx=(0, 4))

        # ---- Row 3: Candidate Strip ----
        cand_outer = tk.Frame(container, bg=BG_SURFACE, height=38)
        cand_outer.pack(fill="x", pady=(0, 4))
        cand_outer.pack_propagate(False)

        self.cand_frame = tk.Frame(cand_outer, bg=BG_SURFACE)
        self.cand_frame.pack(side="left", fill="both", expand=True, padx=6, pady=3)

        self.page_lbl = tk.Label(
            cand_outer,
            text="",
            bg=BG_SURFACE,
            fg=FG_MUTED,
            font=(FONT_FAMILY, 8),
            padx=8,
        )
        self.page_lbl.pack(side="right")

        # ---- Row 4: Status & Shortcut Hint ----
        self.status_lbl = tk.Label(
            container,
            text="",
            bg=BG_MAIN,
            fg=FG_MUTED,
            anchor="w",
            font=(FONT_FAMILY, 8),
        )
        self.status_lbl.pack(fill="x")

        # Keyboard bindings on Entry & Root
        self.entry.bind("<Tab>", self._on_tab)
        self.entry.bind("<Return>", self._on_enter)
        self.entry.bind("<Control-Return>", self._on_ctrl_enter)
        self.entry.bind("<Control-t>", self._on_ctrl_t)
        self.entry.bind("<Control-T>", self._on_ctrl_t)
        self.entry.bind("<Escape>", self._on_escape)
        self.entry.bind("<space>", self._on_space)
        self.entry.bind("<KeyPress>", self._on_keypress)
        self.entry.bind("<Prior>", lambda e: self._change_page(-1))
        self.entry.bind("<Next>", lambda e: self._change_page(1))
        self.entry.bind("<Down>", lambda e: self._change_page(1))
        self.entry.bind("<Up>", lambda e: self._change_page(-1))

    # ---- Dragging ----
    def _start_drag(self, event):
        self._drag_offset = (event.x_root - self.root.winfo_x(), event.y_root - self.root.winfo_y())

    def _on_drag(self, event):
        x = event.x_root - self._drag_offset[0]
        y = event.y_root - self._drag_offset[1]
        self.root.geometry(f"+{x}+{y}")

    # ---- Window Visibility & Foreground Tracking ----
    def _poll_foreground_window(self):
        fg = get_foreground_window()
        if fg and fg != self.self_hwnd:
            self.target_hwnd = fg
        self.root.after(250, self._poll_foreground_window)

    def _on_hotkey_from_thread(self):
        self.root.after(0, self.toggle_visibility)

    def toggle_visibility(self):
        if self.visible:
            self.hide_bar()
        else:
            self.show_bar()

    def show_bar(self):
        fg = get_foreground_window()
        if fg and fg != self.self_hwnd:
            self.target_hwnd = fg
        self.visible = True
        self.root.deiconify()
        self.root.attributes("-topmost", True)
        self.root.lift()
        self.root.focus_force()
        self.entry.focus_set()
        self.entry.icursor("end")

    def hide_bar(self):
        self.visible = False
        self.root.withdraw()

    def quit_app(self):
        try:
            self.hotkey.stop()
        except Exception:
            pass
        try:
            self.engine.close()
        except Exception:
            pass
        self.root.destroy()

    # ---- Mode & Settings ----
    def set_mode(self, mode: str):
        self.mode = mode
        self.page = 0
        self.is_phrase_prediction = False
        self._update_mode_styles()
        self._recompute_candidates()
        self.entry.focus_set()

    def toggle_version(self):
        self.cj_version = 5 if self.cj_version == 3 else 3
        self.engine.set_version(self.cj_version)
        self.btn_ver.configure(text=f"倉頡{'三代' if self.cj_version == 3 else '五代'}")
        self._recompute_candidates()
        self._refresh_status(f"已切換至 倉頡{'三代 (Windows/香港標準)' if self.cj_version == 3 else '五代'}")
        self.entry.focus_set()

    def toggle_output_mode(self):
        order = ["word", "word_code", "code"]
        self.output_mode = order[(order.index(self.output_mode) + 1) % len(order)]
        labels = {
            "word": ("輸出: 中文字", FG_PRIMARY, "目前選字時會輸入【中文字】"),
            "word_code": ("輸出: 字+倉頡碼", FG_SUCCESS, "目前選字時會輸入【中文字（倉頡碼）】"),
            "code": ("輸出: 純倉頡碼", FG_CANGJIE, "目前選字時會輸入【倉頡碼】"),
        }
        label, fg, msg = labels[self.output_mode]
        self.btn_out.configure(text=label, fg=fg)
        self._refresh_status(msg)
        self.entry.focus_set()

    def _update_mode_styles(self):
        if self.mode == "cangjie":
            self.btn_mode_cj.configure(bg=BG_ACCENT, fg="#ffffff", activebackground=BG_ACCENT_DARK)
            self.btn_mode_en.configure(bg=BG_CHIP, fg=FG_SECONDARY, activebackground=BG_CHIP_HOVER)
            self.page_size = 9
            self.btn_online.configure(state="disabled", fg=FG_MUTED)
        else:
            self.btn_mode_en.configure(bg=BG_ACCENT, fg="#ffffff", activebackground=BG_ACCENT_DARK)
            self.btn_mode_cj.configure(bg=BG_CHIP, fg=FG_SECONDARY, activebackground=BG_CHIP_HOVER)
            self.page_size = 5
            self.btn_online.configure(state="normal", fg=FG_SECONDARY)

    def clear_input(self):
        self.input_var.set("")
        self.is_phrase_prediction = False
        self.candidates = []
        self.lookup_items = []
        self.page = 0
        self.radical_lbl.configure(text="")
        self._render_candidates()
        self.entry.focus_set()

    def _refresh_status(self, msg: str, color: str = FG_MUTED):
        self.status_lbl.configure(text=msg, fg=color)

    # ---- Keyboard Handlers ----
    def _on_tab(self, event):
        self.set_mode("english" if self.mode == "cangjie" else "cangjie")
        return "break"

    def _on_escape(self, event):
        if self.input_var.get() or self.is_phrase_prediction:
            self.clear_input()
            self._refresh_status("已清除 · 再按一次 Esc 隱藏頂欄")
        else:
            self.hide_bar()
        return "break"

    def _on_space(self, event):
        # In Cangjie mode, Space commits candidate #1 (just like normal Windows Cangjie!)
        if self.mode == "cangjie" and self.candidates:
            idx = self.page * self.page_size
            if idx < len(self.candidates):
                self._commit_candidate(self.candidates[idx])
                return "break"
        return None

    def _on_enter(self, event):
        if self.lookup_items:
            # Copy Chinese -> Cangjie breakdown to clipboard
            summary = "  ".join(f"{ch}:{rads}({code})" for ch, code, rads in self.lookup_items)
            self._copy_to_clipboard(summary)
            self._refresh_status(f"已複製倉頡碼: {summary}", FG_SUCCESS)
            return "break"
        if self.candidates:
            idx = self.page * self.page_size
            if idx < len(self.candidates):
                self._commit_candidate(self.candidates[idx])
                return "break"
        return "break"

    def _on_ctrl_enter(self, event):
        # Copy the first candidate's Cangjie code to clipboard
        if self.candidates:
            idx = self.page * self.page_size
            if idx < len(self.candidates):
                cand = self.candidates[idx]
                txt = f"{cand.radicals} ({cand.code})"
                self._copy_to_clipboard(txt)
                self._refresh_status(f"已複製倉頡碼: {cand.text} → {txt}", FG_SUCCESS)
        return "break"

    def _on_ctrl_t(self, event):
        self.trigger_online_translate()
        return "break"

    def _on_keypress(self, event):
        # Number keys 1-9 pick candidate directly when candidates are displayed
        ch = event.char
        if ch and ch in "123456789" and self.candidates:
            offset = int(ch) - 1
            if offset < self.page_size:
                idx = self.page * self.page_size + offset
                if idx < len(self.candidates):
                    self._commit_candidate(self.candidates[idx])
                    return "break"

        # Page navigation with - / = in Cangjie mode
        if self.mode == "cangjie" and self.candidates:
            if ch == "=" or ch == "]":
                self._change_page(1)
                return "break"
            if ch == "-" or ch == "[":
                self._change_page(-1)
                return "break"

        return None

    def _change_page(self, delta: int):
        if not self.candidates:
            return "break"
        max_page = max(0, (len(self.candidates) - 1) // self.page_size)
        new_page = max(0, min(max_page, self.page + delta))
        if new_page != self.page:
            self.page = new_page
            self._render_candidates()
        return "break"

    # ---- Lookup & Candidate Rendering ----
    def _on_input_change(self, *_):
        self.page = 0
        self.is_phrase_prediction = False
        self._recompute_candidates()

    def _recompute_candidates(self):
        raw = self.input_var.get()
        self.lookup_items = []

        if not raw.strip():
            self.radical_lbl.configure(text="")
            if not self.is_phrase_prediction:
                self.candidates = []
            self._render_candidates()
            return

        # Auto-detect Chinese characters -> instant Chinese to Cangjie lookup in ANY mode
        if contains_cjk(raw):
            self.candidates = []
            self.lookup_items = self.engine.lookup_chinese_to_cangjie(raw)
            self.radical_lbl.configure(text="查倉頡碼")
            self._render_lookup_items()
            self._refresh_status("自動查碼模式 · 按 Enter 或點擊即可複製倉頡碼")
            return

        if self.mode == "cangjie":
            clean = raw.strip().lower()
            self.radical_lbl.configure(text=code_to_radicals(clean))
            self.candidates = self.engine.lookup_cangjie(clean, limit=54)
            self._render_candidates()
            if self.candidates:
                self._refresh_status(
                    "倉頡模式 · Space/1-9 選字 · * 萬用字元 (例: o*r) · -/= 翻頁 · Tab 切英→中"
                )
            else:
                self._refresh_status("找不到符合的倉頡字碼 · 可嘗試切換 倉頡三代/五代 或使用 * 萬用字元")
        else:
            self.radical_lbl.configure(text="EN → 中")
            self.candidates = self.engine.lookup_english(raw, limit=25)
            self._render_candidates()
            if self.candidates:
                self._refresh_status(
                    "英→中預測 · 1-5/Enter 直接輸入中文字 · 右鍵或 Ctrl+Enter 複製倉頡碼 · Ctrl+T 線上翻譯整句"
                )
            else:
                self._refresh_status("離線詞庫無完全匹配 · 按 Ctrl+T 可進行線上整句翻譯")

    def trigger_online_translate(self):
        raw = self.input_var.get().strip()
        if not raw or contains_cjk(raw):
            return
        self._online_req_id += 1
        req_id = self._online_req_id
        self._refresh_status("正在線上翻譯並轉換倉頡碼...", FG_CANGJIE)

        def worker():
            res = self.engine.translate_english_online(raw)
            self.root.after(0, lambda: self._on_online_result(req_id, res))

        threading.Thread(target=worker, daemon=True).start()

    def _on_online_result(self, req_id: int, cand: Optional[Candidate]):
        if req_id != self._online_req_id:
            return
        if cand is None:
            self._refresh_status("線上翻譯失敗 (請檢查網絡連線)", "#f87171")
            return
        # Put online translation at position #1 without duplicating existing candidate
        self.candidates = [cand] + [c for c in self.candidates if c.text != cand.text]
        self.page = 0
        self._render_candidates()
        self._refresh_status(f"線上翻譯完成: {cand.text} [{cand.radicals} / {cand.code}] · 按 Enter 輸入", FG_SUCCESS)

    def _clear_cand_widgets(self):
        for w in self.cand_frame.winfo_children():
            w.destroy()

    def _render_lookup_items(self):
        self._clear_cand_widgets()
        self.page_lbl.configure(text=f"共 {len(self.lookup_items)} 字")

        for ch, code, rads in self.lookup_items[:8]:
            text = f"{ch}  {rads} ({code})"
            btn = tk.Button(
                self.cand_frame,
                text=text,
                command=lambda c=ch, k=code, r=rads: self._copy_single_lookup(c, k, r),
                bg=BG_CHIP,
                fg=FG_CANGJIE,
                activebackground=BG_CHIP_HOVER,
                activeforeground="#ffffff",
                relief="flat",
                bd=0,
                padx=8,
                pady=2,
                cursor="hand2",
                font=(FONT_FAMILY, 10),
            )
            btn.pack(side="left", padx=(0, 6))

    def _copy_single_lookup(self, ch: str, code: str, rads: str):
        val = f"{rads} ({code})"
        self._copy_to_clipboard(val)
        self._refresh_status(f"已複製 {ch} 的倉頡碼: {val}", FG_SUCCESS)

    def _render_candidates(self):
        self._clear_cand_widgets()
        if not self.candidates:
            placeholder = (
                "輸入倉頡字母 (例: oiar → 倉, onf → 你, vnd → 好) 或貼上中文查碼"
                if self.mode == "cangjie"
                else "輸入英文單字預測中文並顯示倉頡碼 (例: apple, happy, computer)"
            )
            tk.Label(
                self.cand_frame,
                text=placeholder,
                bg=BG_SURFACE,
                fg=FG_MUTED,
                font=(FONT_FAMILY, 9),
            ).pack(side="left", padx=4)
            self.page_lbl.configure(text="")
            return

        if self.is_phrase_prediction:
            tk.Label(
                self.cand_frame,
                text="聯想:",
                bg=BG_SURFACE,
                fg=FG_CANGJIE,
                font=(FONT_FAMILY, 9, "bold"),
            ).pack(side="left", padx=(2, 6))

        start = self.page * self.page_size
        slice_cands = self.candidates[start : start + self.page_size]
        total_pages = max(1, (len(self.candidates) + self.page_size - 1) // self.page_size)
        self.page_lbl.configure(text=f"{self.page + 1}/{total_pages}" if total_pages > 1 else "")

        for i, cand in enumerate(slice_cands):
            num = i + 1
            if self.mode == "cangjie" and not self.is_phrase_prediction:
                extra = f" {cand.hint}" if (not cand.is_exact and cand.hint) else ""
                label = f"{num} {cand.text}{extra}"
                fg = FG_PRIMARY if cand.is_exact else FG_SECONDARY
            elif self.is_phrase_prediction:
                label = f"{num} {cand.text}"
                fg = FG_PRIMARY
            else:
                # English -> Chinese mode: show Chinese word + Cangjie radicals & keys
                code_str = f"{cand.radicals} | {cand.code}"
                short_code = code_str if len(code_str) <= 22 else code_str[:21] + "…"
                label = f"{num} {cand.text} [{short_code}]"
                fg = FG_PRIMARY

            btn = tk.Button(
                self.cand_frame,
                text=label,
                command=lambda c=cand: self._commit_candidate(c),
                bg=BG_CHIP,
                fg=fg,
                activebackground=BG_ACCENT,
                activeforeground="#ffffff",
                relief="flat",
                bd=0,
                padx=8,
                pady=2,
                cursor="hand2",
                font=(FONT_FAMILY, 10),
            )
            btn.bind("<Button-3>", lambda e, c=cand: self._copy_cand_code(c))
            btn.bind("<Enter>", lambda e, c=cand: self._preview_candidate(c))
            btn.pack(side="left", padx=(0, 5))

    def _preview_candidate(self, cand: Candidate):
        hint = f" · {cand.hint}" if cand.hint else ""
        self._refresh_status(f"{cand.text}  →  倉頡: {cand.radicals} ({cand.code}){hint}", FG_CANGJIE)

    def _copy_cand_code(self, cand: Candidate):
        val = f"{cand.radicals} ({cand.code})"
        self._copy_to_clipboard(val)
        self._refresh_status(f"已複製 {cand.text} 的倉頡碼: {val}", FG_SUCCESS)

    def _copy_to_clipboard(self, text: str):
        self.root.clipboard_clear()
        self.root.clipboard_append(text)
        self.root.update_idletasks()

    # ---- Committing Output into Active Windows App ----
    def _commit_candidate(self, cand: Candidate):
        if self.output_mode == "code":
            text_to_send = f"{cand.radicals} ({cand.code})"
        elif self.output_mode == "word_code":
            text_to_send = f"{cand.text}（{cand.radicals} | {cand.code}）"
        else:
            text_to_send = cand.text

        # Send directly into the previously focused Windows application
        sent = False
        if self.target_hwnd and self.target_hwnd != self.self_hwnd:
            sent = commit_text_to_window(self.target_hwnd, text_to_send)

        if not sent:
            self._copy_to_clipboard(text_to_send)

        # Keep focus cleanly on the bar if user wants to continue typing smoothly
        self.root.after(10, self._after_commit, cand, text_to_send, sent)

    def _after_commit(self, cand: Candidate, text_sent: str, sent_to_app: bool):
        self.root.lift()
        self.root.focus_force()
        self.entry.focus_set()

        self.last_committed = (self.last_committed + cand.text)[-4:]
        self.input_var.set("")
        self.page = 0

        # Show next-word phrase prediction automatically in Cangjie mode
        if self.mode == "cangjie" and self.output_mode == "word":
            preds = self.engine.predict_next_words(self.last_committed, limit=18)
            if preds:
                self.is_phrase_prediction = True
                self.candidates = preds
                self._render_candidates()
            else:
                self.is_phrase_prediction = False
                self.candidates = []
                self._render_candidates()
        else:
            self.is_phrase_prediction = False
            self.candidates = []
            self._render_candidates()

        action = "已輸入" if sent_to_app else "已複製"
        self._refresh_status(
            f"{action}: {text_sent}  (倉頡: {cand.radicals} / {cand.code})",
            FG_SUCCESS,
        )

    def run(self):
        self.root.mainloop()


def main():
    app = CangjieBarApp()
    app.run()


if __name__ == "__main__":
    main()
