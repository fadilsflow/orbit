use super::*;

use crate::chat::ChatThread;

impl Store {
    pub fn chat_thread(&self, id: &str) -> Result<Option<ChatThread>> {
        Ok(self
            .db
            .query_row(
                "SELECT data FROM chat_threads WHERE session_id=?1",
                [id],
                |row| decode(0, &row.get::<_, String>(0)?),
            )
            .optional()?)
    }

    pub fn save_chat_thread(&self, id: &str, thread: &ChatThread) -> Result<()> {
        self.db.execute(
            "INSERT INTO chat_threads (session_id,data,updated_at) VALUES (?1,?2,?3)
             ON CONFLICT(session_id) DO UPDATE SET data=excluded.data,updated_at=excluded.updated_at",
            params![id, serde_json::to_string(thread)?, now()],
        )?;
        Ok(())
    }

    pub fn suspend_chat_session(&self, id: &str, thread: &ChatThread) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO chat_threads (session_id,data,updated_at) VALUES (?1,?2,?3)
             ON CONFLICT(session_id) DO UPDATE SET data=excluded.data,updated_at=excluded.updated_at",
            params![id, serde_json::to_string(thread)?, now()],
        )?;
        tx.execute(
            "UPDATE terminal_sessions SET status='exited',exit_code=NULL,error=NULL,
             resume_pending=1,updated_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn chat_native_session(&self, id: &str, native: &str) -> Result<()> {
        self.db.execute(
            "UPDATE terminal_sessions SET native_session_id=?2,resume_id=?2,
             native_session_source='detected',is_agent_session=1,updated_at=?3
             WHERE id=?1",
            params![id, native, now()],
        )?;
        Ok(())
    }

    pub fn clear_chat_native_session(&self, id: &str) -> Result<()> {
        self.db.execute(
            "UPDATE terminal_sessions SET native_session_id=NULL,resume_id=NULL,
             native_session_source=NULL,updated_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn touch_session(&self, id: &str) -> Result<()> {
        self.db.execute(
            "UPDATE terminal_sessions SET last_used_at=?2,updated_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        Ok(())
    }

    pub fn prompt_title(&self, id: &str, title: &str) -> Result<bool> {
        Ok(self.db.execute(
            "UPDATE terminal_sessions SET title=?2,title_mode='prompt',updated_at=?3
             WHERE id=?1 AND title_mode='default'",
            params![id, title, now()],
        )? > 0)
    }
}
