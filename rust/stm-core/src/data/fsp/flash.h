typedef enum e_flash_result
{
    FLASH_RESULT_BLANK = 0,
    FLASH_RESULT_NOT_BLANK = 1,
    FLASH_RESULT_BGO_ACTIVE = 2,
} flash_result_t;
typedef enum e_flash_startup_area_swap
{
    FLASH_STARTUP_AREA_BTFLG = 0,
    FLASH_STARTUP_AREA_BLOCK0 = 0x2,
    FLASH_STARTUP_AREA_BLOCK1 = 0x3,
} flash_startup_area_swap_t;
typedef enum e_flash_event
{
    FLASH_EVENT_ERASE_COMPLETE = 0,
    FLASH_EVENT_WRITE_COMPLETE = 1,
    FLASH_EVENT_BLANK = 2,
    FLASH_EVENT_NOT_BLANK = 3,
    FLASH_EVENT_ERR_DF_ACCESS = 4,
    FLASH_EVENT_ERR_CF_ACCESS = 5,
    FLASH_EVENT_ERR_CMD_LOCKED = 6,
    FLASH_EVENT_ERR_FAILURE = 7,
    FLASH_EVENT_ERR_ONE_BIT = 8,
    FLASH_EVENT_ERR_TWO_BIT = 9,
    FLASH_EVENT_ERR_ECC = 10,
} flash_event_t;
typedef enum e_flash_id_code_mode
{
    FLASH_ID_CODE_MODE_UNLOCKED = 0,
    FLASH_ID_CODE_MODE_LOCKED_WITH_ALL_ERASE_SUPPORT = 0xC000,
    FLASH_ID_CODE_MODE_LOCKED = 0x8000,
} flash_id_code_mode_t;
typedef enum e_flash_status
{
    FLASH_STATUS_IDLE = 0,
    FLASH_STATUS_BUSY = 1,
} flash_status_t;
typedef enum e_flash_arc
{
    FLASH_ARC_SEC = 0,
    FLASH_ARC_OEMBL = 1,
    FLASH_ARC_NSEC_0 = 2,
    FLASH_ARC_NSEC_1 = 3,
    FLASH_ARC_NSEC_2 = 4,
    FLASH_ARC_NSEC_3 = 5,
} flash_arc_t;
typedef struct st_flash_block_info { uint32_t block_section_st_addr; uint32_t block_section_end_addr; uint32_t block_size; uint32_t block_size_write; } flash_block_info_t;
typedef struct st_flash_regions { uint32_t num_regions; const flash_block_info_t * p_block_array; } flash_regions_t;
typedef struct st_flash_info { flash_regions_t code_flash; flash_regions_t data_flash; } flash_info_t;
typedef struct st_flash_user_cb_data { flash_event_t event; uint32_t data; void * p_context; } flash_callback_args_t;
typedef struct st_flash_cfg { bool data_flash_bgo; void * p_extend; void * p_context; uint8_t ipl; IRQn_Type irq; uint8_t err_ipl; IRQn_Type err_irq; } flash_cfg_t;
typedef struct st_flash_hp_instance_ctrl { uint32_t opened; } flash_hp_instance_ctrl_t;
typedef struct st_flash_instance { void * p_ctrl; const flash_cfg_t * p_cfg; void * p_api; } flash_instance_t;
#define BSP_FEATURE_FLASH_DATA_FLASH_START (0x08000000U)
#define BSP_DATA_FLASH_SIZE_BYTES (8192)
#define BSP_FEATURE_FLASH_HP_DF_BLOCK_SIZE (64U)
#define BSP_FEATURE_FLASH_HP_DF_WRITE_SIZE (4U)