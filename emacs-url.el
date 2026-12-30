;;; emacs-url.el --- Dispatch emacs:// URLs in GNU Emacs -*- lexical-binding: t; -*-

;; Copyright (C) 2026 Michael Olson <mwolson@gnu.org>

;; Version: 0.1.0
;; Author: Michael Olson <mwolson@gnu.org>
;; Maintainer: Michael Olson <mwolson@gnu.org>
;; URL: https://github.com/mwolson/emacs-url-handler
;; SPDX-License-Identifier: GPL-3.0-or-later
;; Keywords: convenience, tools
;; Package-Requires: ((emacs "29.1"))

;; This file is NOT part of GNU Emacs.

;; This program is free software; you can redistribute it and/or modify
;; it under the terms of the GNU General Public License as published by
;; the Free Software Foundation, either version 3 of the License, or
;; (at your option) any later version.

;; This program is distributed in the hope that it will be useful,
;; but WITHOUT ANY WARRANTY; without even the implied warranty of
;; MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
;; GNU General Public License for more details.

;; You should have received a copy of the GNU General Public License
;; along with this program.  If not, see <https://www.gnu.org/licenses/>.

;;; Commentary:

;; Emacs-side dispatcher for `emacs://<action>/<parts...>' URLs opened by
;; `emacs-open' (from emacs-url-handler).
;;
;; Quick start (`package-vc'):
;;
;;   (use-package emacs-url
;;     :vc (:url "https://github.com/mwolson/emacs-url-handler"
;;          :main-file "emacs-url.el")
;;     :defer t)
;;
;; To register the OS-level `emacs://' scheme handler from the installed
;; package directory, run `M-x emacs-url-install-os-handler' (or execute
;; `scripts/install' from a checkout).

;;; Code:

(require 'subr-x)

(declare-function pr-review "pr-review" (url))

(defgroup emacs-url nil
  "Dispatch `emacs://' URLs in Emacs."
  :group 'convenience
  :prefix "emacs-url-")

;;;###autoload
(defcustom emacs-url-handlers
  '(("pr-review" . emacs-url-pr-review))
  "Alist mapping `emacs://<action>/...' action names to handler functions.
Each handler is called with (PARTS QUERY), where PARTS is a list of
decoded path segments after the action and QUERY is an alist of
\(KEY . VALUE) string pairs."
  :type '(alist :key-type string :value-type function)
  :group 'emacs-url)

(defun emacs-url-pr-review (parts &optional query)
  "Open a pull request in `pr-review' from `emacs://pr-review/...' PARTS.
PARTS is (HOST OWNER... REPO NUMBER).  Optional QUERY may include
an \"anchor\" key for jumping to a review comment."
  (unless (>= (length parts) 4)
    (user-error "emacs://pr-review requires host/owner/repo/number, got: %S" parts))
  (let* ((host (car parts))
         (number (car (last parts)))
         (repo-parts (butlast (cdr parts)))
         (anchor (cdr (assoc "anchor" query)))
         (path-segment (if (string-match-p "gitlab" host)
                           "/-/merge_requests/"
                         "/pull/"))
         (url (concat "https://" host "/"
                      (string-join repo-parts "/")
                      path-segment number
                      (when (and anchor (not (string-empty-p anchor)))
                        (concat "#" anchor)))))
    (unless (require 'pr-review nil t)
      (user-error "emacs-url: package `pr-review' is not installed"))
    (pr-review url)))

;;;###autoload
(defun emacs-url-dispatch (action parts &optional query)
  "Dispatch an `emacs://ACTION/PARTS...' URL via `emacs-url-handlers'.
ACTION is the action string, PARTS is the list of decoded path
segments, and optional QUERY is an alist of (KEY . VALUE) strings."
  (select-frame-set-input-focus (selected-frame))
  (if-let* ((handler (cdr (assoc action emacs-url-handlers))))
      (funcall handler parts query)
    (user-error "No handler registered in `emacs-url-handlers' for %S" action)))

;;;###autoload
(defun emacs-url-install-os-handler ()
  "Register the OS-level `emacs://' URL scheme handler.
Prefers an installed `emacs-open' binary on `exec-path' (running
`emacs-open --install-handler'), falling back to building from source
via `scripts/install' in the installed package directory."
  (interactive)
  (let* ((bin (executable-find "emacs-open"))
         (cmd (if bin
                  (list bin "--install-handler")
                (let* ((lib (or (locate-library "emacs-url")
                                (user-error "Cannot locate `emacs-url' library directory")))
                       (script (expand-file-name "scripts/install" (file-name-directory lib))))
                  (unless (file-executable-p script)
                    (user-error "Neither `emacs-open' nor executable %s found" script))
                  (list script))))
         (buf (get-buffer-create "*emacs-url-install*"))
         (status (with-current-buffer buf
                   (erase-buffer)
                   (apply #'call-process (car cmd) nil t t (cdr cmd))))
         (output (string-trim (with-current-buffer buf (buffer-string)))))
    (if (zerop status)
        (message "%s"
                 (if (string-empty-p output)
                     "emacs-url: OS handler already up to date"
                   (format "emacs-url: %s" output)))
      (display-buffer buf)
      (user-error "emacs-url: installer exited with status %d" status))))

(provide 'emacs-url)

;;; emacs-url.el ends here
