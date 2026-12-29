;;; test_emacs_url.el --- ERT tests for emacs-url.el -*- lexical-binding: t; -*-

(require 'ert)
(require 'cl-lib)
(require 'emacs-url)

(ert-deftest emacs-url-test-dispatch-calls-registered-handler ()
  (let (called)
    (cl-letf (((symbol-function 'select-frame-set-input-focus) #'ignore))
      (let ((emacs-url-handlers
             (list (cons "demo" (lambda (parts query)
                                  (setq called (list parts query)))))))
        (emacs-url-dispatch "demo" '("a" "b") '(("k" . "v")))
        (should (equal called '(("a" "b") (("k" . "v")))))))))

(ert-deftest emacs-url-test-dispatch-errors-on-unknown-action ()
  (cl-letf (((symbol-function 'select-frame-set-input-focus) #'ignore))
    (let ((emacs-url-handlers nil))
      (should-error (emacs-url-dispatch "missing" nil nil) :type 'user-error))))

(ert-deftest emacs-url-test-pr-review-github-and-anchor ()
  (let (opened-url)
    (cl-letf (((symbol-function 'require)
               (lambda (feature &rest _args) (eq feature 'pr-review)))
              ((symbol-function 'pr-review)
               (lambda (url) (setq opened-url url))))
      (emacs-url-pr-review '("github.com" "pingdotgg" "t3code" "1234")
                           '(("anchor" . "discussion_r99")))
      (should (equal opened-url
                     "https://github.com/pingdotgg/t3code/pull/1234#discussion_r99")))))

(ert-deftest emacs-url-test-pr-review-gitlab-subgroups ()
  (let (opened-url)
    (cl-letf (((symbol-function 'require)
               (lambda (feature &rest _args) (eq feature 'pr-review)))
              ((symbol-function 'pr-review)
               (lambda (url) (setq opened-url url))))
      (emacs-url-pr-review '("gitlab.example.com" "org" "team" "repo" "77") nil)
      (should (equal opened-url
                     "https://gitlab.example.com/org/team/repo/-/merge_requests/77")))))

(ert-deftest emacs-url-test-pr-review-rejects-short-parts ()
  (should-error (emacs-url-pr-review '("github.com" "owner" "repo")) :type 'user-error))

;;; test_emacs_url.el ends here
