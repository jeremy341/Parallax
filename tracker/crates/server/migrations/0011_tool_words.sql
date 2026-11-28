-- Words in the prompts of each row, summed. NULL when any prompt in the row did not report its word count
-- (rows written before this migration stay NULL until their days are rebuilt).
ALTER TABLE user_tool_days ADD COLUMN prompt_words BIGINT;
