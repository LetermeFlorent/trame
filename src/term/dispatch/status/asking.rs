use crate::term::screen::Screen;

impl Screen {
    pub fn ask(&mut self, question: Option<String>) {
        if question.is_some() {
            self.attention.clone_from(&question);
        }
        self.status.question = question;
    }

    pub fn program_asking(&self) -> bool {
        self.status.asking()
    }

    pub fn question(&self) -> Option<&str> {
        self.status.question.as_deref()
    }

    pub fn shell_in_front(&mut self, front: bool) {
        self.status.follow_shell(front);
    }
}
