typedef enum e_usb_speed
{
    USB_SPEED_LS = 0,
    USB_SPEED_FS = 1,
    USB_SPEED_HS = 2,
} usb_speed_t;
typedef enum e_usb_setup_status
{
    USB_SETUP_STATUS_ACK = 0,
    USB_SETUP_STATUS_STALL = 1,
} usb_setup_status_t;
typedef enum e_usb_status
{
    USB_STATUS_POWERED = 0,
    USB_STATUS_DEFAULT = 1,
    USB_STATUS_ADDRESS = 2,
    USB_STATUS_CONFIGURED = 3,
    USB_STATUS_SUSPEND = 4,
    USB_STATUS_RESUME = 5,
    USB_STATUS_DETACH = 6,
    USB_STATUS_REQUEST = 7,
    USB_STATUS_REQUEST_COMPLETE = 8,
    USB_STATUS_READ_COMPLETE = 9,
    USB_STATUS_WRITE_COMPLETE = 10,
    USB_STATUS_BC = 11,
    USB_STATUS_OVERCURRENT = 12,
    USB_STATUS_NOT_SUPPORT = 13,
    USB_STATUS_NONE = 14,
    USB_STATUS_MSC_CMD_COMPLETE = 15,
} usb_status_t;
typedef enum e_usb_class
{
    USB_CLASS_PCDC = 0x80,
    USB_CLASS_PCDCC = 0x81,
    USB_CLASS_PCDC2 = 0x82,
    USB_CLASS_PCDCC2 = 0x83,
    USB_CLASS_PHID = 0x84,
    USB_CLASS_PHID2 = 0x85,
    USB_CLASS_PAUD = 0x86,
    USB_CLASS_PPRN = 0x87,
    USB_CLASS_DFU = 0x88,
    USB_CLASS_PUVC = 0x89,
    USB_CLASS_PVND = 0x8A,
    USB_CLASS_HCDC = 0x8B,
    USB_CLASS_HCDCC = 0x8C,
    USB_CLASS_HHID = 0x8D,
    USB_CLASS_HVND = 0x8E,
    USB_CLASS_HMSC = 0x8F,
    USB_CLASS_PMSC = 0x90,
    USB_CLASS_HPRN = 0x91,
    USB_CLASS_HUVC = 0x92,
    USB_CLASS_HAUD = 0x93,
    USB_CLASS_REQUEST = 0x94,
    USB_CLASS_HUB = 0x95,
    USB_CLASS_END = 0x96,
} usb_class_t;
typedef enum e_usb_bcport
{
    USB_BCPORT_SDP = 0,
    USB_BCPORT_CDP = 1,
    USB_BCPORT_DCP = 2,
} usb_bcport_t;
typedef enum e_usb_onoff
{
    USB_OFF = 0,
    USB_ON = 1,
} usb_onoff_t;
typedef enum e_usb_transfer
{
    USB_TRANSFER_READ = 0,
    USB_TRANSFER_WRITE = 1,
} usb_transfer_t;
typedef enum e_usb_transfer_type
{
    USB_TRANSFER_TYPE_BULK = 0,
    USB_TRANSFER_TYPE_INT = 1,
    USB_TRANSFER_TYPE_ISO = 2,
} usb_transfer_type_t;
typedef enum e_usb_mode
{
    USB_MODE_HOST = 1,
    USB_MODE_PERI = 2,
} usb_mode_t;
typedef enum e_usb_compliancetest_status
{
    USB_COMPLIANCETEST_ATTACH = 0,
    USB_COMPLIANCETEST_DETACH = 1,
    USB_COMPLIANCETEST_TPL = 2,
    USB_COMPLIANCETEST_NOTTPL = 3,
    USB_COMPLIANCETEST_HUB = 4,
    USB_COMPLIANCETEST_OVRC = 5,
    USB_COMPLIANCETEST_NORES = 6,
    USB_COMPLIANCETEST_SETUP_ERR = 7,
} usb_compliancetest_status_t;
typedef enum e_usb_address
{
    USB_ADDRESS1 = 1,
    USB_ADDRESS2 = 2,
    USB_ADDRESS3 = 3,
    USB_ADDRESS4 = 4,
    USB_ADDRESS5 = 5,
} usb_address_t;
#define USB_BREQUEST (0xFF00U)
#define USB_GET_STATUS (0x0000U)
#define USB_CLEAR_FEATURE (0x0100U)
#define USB_REQRESERVED (0x0200U)
#define USB_SET_FEATURE (0x0300U)
#define USB_REQRESERVED1 (0x0400U)
#define USB_SET_ADDRESS (0x0500U)
#define USB_GET_DESCRIPTOR (0x0600U)
#define USB_SET_DESCRIPTOR (0x0700U)
#define USB_GET_CONFIGURATION (0x0800U)
#define USB_SET_CONFIGURATION (0x0900U)
#define USB_GET_INTERFACE (0x0A00U)
#define USB_SET_INTERFACE (0x0B00U)
#define USB_SYNCH_FRAME (0x0C00U)
#define USB_HOST_TO_DEV (0x0000U)
#define USB_DEV_TO_HOST (0x0080U)
#define USB_STANDARD (0x0000U)
#define USB_CLASS (0x0020U)
#define USB_VENDOR (0x0040U)
#define USB_DEVICE (0x0000U)
#define USB_INTERFACE (0x0001U)
#define USB_ENDPOINT (0x0002U)
#define USB_OTHER (0x0003U)
#define USB_NULL (0x0U)
#define USB_IP0 (0)
#define USB_IP1 (1)
#define USB_PIPE0 (0x0U)
#define USB_PIPE1 (0x1U)
#define USB_PIPE2 (0x2U)
#define USB_PIPE3 (0x3U)
#define USB_PIPE4 (0x4U)
#define USB_PIPE5 (0x5U)
#define USB_PIPE6 (0x6U)
#define USB_PIPE7 (0x7U)
#define USB_PIPE8 (0x8U)
#define USB_PIPE9 (0x9U)
#define USB_EP0 (0x0U)
#define USB_EP1 (0x1U)
#define USB_EP2 (0x2U)
#define USB_EP3 (0x3U)
#define USB_EP4 (0x4U)
#define USB_EP5 (0x5U)
#define USB_EP6 (0x6U)
#define USB_EP7 (0x7U)
#define USB_EP8 (0x8U)
#define USB_EP9 (0x9U)
#define USB_EP10 (0xAU)
#define USB_EP11 (0xBU)
#define USB_EP12 (0xCU)
#define USB_EP13 (0xDU)
#define USB_EP14 (0xEU)
#define USB_EP15 (0xFU)
#define USB_EP_DIR (0x0080U)
#define USB_EP_DIR_IN (0x0080U)
#define USB_EP_DIR_OUT (0x0000U)
#define USB_DT_DEVICE (0x01U)
#define USB_DT_CONFIGURATION (0x02U)
#define USB_DT_STRING (0x03U)
#define USB_DT_INTERFACE (0x04U)
#define USB_DT_ENDPOINT (0x05U)
#define USB_DT_DEVICE_QUALIFIER (0x06U)
#define USB_DT_OTHER_SPEED_CONF (0x07U)
#define USB_DT_INTERFACE_POWER (0x08U)
#define USB_DT_OTGDESCRIPTOR (0x09U)
#define USB_DT_HUBDESCRIPTOR (0x29U)
#define USB_IFCLS_NOT (0x00U)
#define USB_IFCLS_AUD (0x01U)
#define USB_IFCLS_CDC (0x02U)
#define USB_IFCLS_CDCC (0x02U)
#define USB_IFCLS_HID (0x03U)
#define USB_IFCLS_PHY (0x05U)
#define USB_IFCLS_IMG (0x06U)
#define USB_IFCLS_PRN (0x07U)
#define USB_IFCLS_MAS (0x08U)
#define USB_IFCLS_HUB (0x09U)
#define USB_IFCLS_CDCD (0x0AU)
#define USB_IFCLS_CHIP (0x0BU)
#define USB_IFCLS_CNT (0x0CU)
#define USB_IFCLS_VID (0x0EU)
#define USB_IFCLS_DIAG (0xDCU)
#define USB_IFCLS_WIRE (0xE0U)
#define USB_IFCLS_APL (0xFEU)
#define USB_IFCLS_VEN (0xFFU)
#define USB_EP_IN (0x80U)
#define USB_EP_OUT (0x00U)
#define USB_EP_ISO (0x01U)
#define USB_EP_BULK (0x02U)
#define USB_EP_INT (0x03U)
#define USB_CF_RESERVED (0x80U)
#define USB_CF_SELFP (0x40U)
#define USB_CF_BUSP (0x00U)
#define USB_CF_RWUPON (0x20U)
#define USB_CF_RWUPOFF (0x00U)
#define USB_DD_BLENGTH (18U)
#define USB_CD_BLENGTH (9U)
#define USB_ID_BLENGTH (9U)
#define USB_ED_BLENGTH (7U)
#define USB_PCDC_SET_LINE_CODING (0x2000U)
#define USB_PCDC_GET_LINE_CODING (0x2100U)
#define USB_PCDC_SET_CONTROL_LINE_STATE (0x2200U)
#define USB_PCDC_SERIAL_STATE (0x20)
#define USB_PCDC_SETUP_TBL_BSIZE (10U)
#define FSP_ERR_USB_FAILED (1500)
#define FSP_ERR_USB_BUSY (1501)
#define FSP_ERR_USB_SIZE_SHORT (1502)
#define FSP_ERR_USB_SIZE_OVER (1503)
#define FSP_ERR_USB_NOT_OPEN (1504)
#define FSP_ERR_USB_NOT_SUSPEND (1505)
#define FSP_ERR_USB_PARAMETER (1506)
typedef void usb_ctrl_t;
typedef uint32_t ULONG;
typedef struct st_usb_descriptor { uint8_t * p_device; uint8_t * p_config_f; uint8_t * p_config_h; uint8_t * p_qualifier; void * p_string; uint8_t num_string; } usb_descriptor_t;
typedef struct st_usb_setup { uint16_t request_type; uint16_t request_value; uint16_t request_index; uint16_t request_length; } usb_setup_t;
typedef struct st_usb_pipe { uint8_t endpoint; uint8_t transfer_type; uint16_t maxpacketsize; } usb_pipe_t;
typedef struct st_usb_info { uint8_t class_type; uint8_t speed; uint8_t device_status; uint8_t bcport; } usb_info_t;
typedef struct st_usb_compliance { usb_compliancetest_status_t status; uint16_t vid; uint16_t pid; } usb_compliance_t;
typedef struct st_usb_event_info { uint8_t module_number; uint8_t device_address; uint8_t pipe; usb_class_t type; uint16_t status; usb_status_t event; uint32_t data_size; usb_setup_t setup; void * p_data; void * p_context; const transfer_instance_t * p_transfer_tx; const transfer_instance_t * p_transfer_rx; } usb_event_info_t;
typedef usb_event_info_t usb_instance_ctrl_t;
typedef usb_event_info_t usb_callback_args_t;
typedef struct st_usb_cfg { usb_mode_t usb_mode; usb_speed_t usb_speed; uint8_t module_number; usb_class_t type; usb_descriptor_t * p_usb_reg; void * usb_complience_cb; IRQn_Type irq; IRQn_Type irq_r; IRQn_Type irq_d0; IRQn_Type irq_d1; IRQn_Type hsirq; IRQn_Type hsirq_d0; IRQn_Type hsirq_d1; uint8_t ipl; uint8_t ipl_r; uint8_t ipl_d0; uint8_t ipl_d1; uint8_t hsipl; uint8_t hsipl_d0; uint8_t hsipl_d1; void (*p_usb_apl_callback)(usb_callback_args_t *); void * p_context; const transfer_instance_t * p_transfer_tx; const transfer_instance_t * p_transfer_rx; void * p_extend; } usb_cfg_t;
typedef struct st_usb_api { fsp_err_t (*open)(usb_ctrl_t * p_ctrl, const usb_cfg_t * p_cfg); fsp_err_t (*close)(usb_ctrl_t * p_ctrl); fsp_err_t (*read)(usb_ctrl_t * p_ctrl, uint8_t * p_buf, uint32_t size, uint8_t destination); fsp_err_t (*write)(usb_ctrl_t * p_ctrl, const uint8_t * p_buf, uint32_t size, uint8_t destination); fsp_err_t (*stop)(usb_ctrl_t * p_ctrl, usb_transfer_t direction, uint8_t destination); fsp_err_t (*suspend)(usb_ctrl_t * p_ctrl); fsp_err_t (*resume)(usb_ctrl_t * p_ctrl); fsp_err_t (*vbusSet)(usb_ctrl_t * p_ctrl, uint16_t state); fsp_err_t (*infoGet)(usb_ctrl_t * p_ctrl, usb_info_t * p_info, uint8_t destination); fsp_err_t (*pipeRead)(usb_ctrl_t * p_ctrl, uint8_t * p_buf, uint32_t size, uint8_t pipe_number); fsp_err_t (*pipeWrite)(usb_ctrl_t * p_ctrl, uint8_t * p_buf, uint32_t size, uint8_t pipe_number); fsp_err_t (*pipeStop)(usb_ctrl_t * p_ctrl, uint8_t pipe_number); fsp_err_t (*usedPipesGet)(usb_ctrl_t * p_ctrl, uint16_t * p_pipe, uint8_t destination); fsp_err_t (*pipeInfoGet)(usb_ctrl_t * p_ctrl, usb_pipe_t * p_info, uint8_t pipe_number); fsp_err_t (*eventGet)(usb_ctrl_t * p_ctrl, usb_status_t * event); fsp_err_t (*callback)(void * p_callback); fsp_err_t (*pullUp)(usb_ctrl_t * p_ctrl, uint8_t state); fsp_err_t (*hostControlTransfer)(usb_ctrl_t * p_ctrl, usb_setup_t * p_setup, uint8_t * p_buf, uint8_t device_address); fsp_err_t (*periControlDataGet)(usb_ctrl_t * p_ctrl, uint8_t * p_buf, uint32_t size); fsp_err_t (*periControlDataSet)(usb_ctrl_t * p_ctrl, uint8_t * p_buf, uint32_t size); fsp_err_t (*periControlStatusSet)(usb_ctrl_t * p_ctrl, usb_setup_status_t status); fsp_err_t (*remoteWakeup)(usb_ctrl_t * p_ctrl); fsp_err_t (*driverActivate)(usb_ctrl_t * p_api_ctrl); fsp_err_t (*callbackMemorySet)(usb_ctrl_t * p_api_ctrl, usb_callback_args_t * p_callback_memory); fsp_err_t (*moduleNumberGet)(usb_ctrl_t * p_ctrl, uint8_t * module_number); fsp_err_t (*classTypeGet)(usb_ctrl_t * p_ctrl, usb_class_t * class_type); fsp_err_t (*deviceAddressGet)(usb_ctrl_t * p_ctrl, uint8_t * device_address); fsp_err_t (*pipeNumberGet)(usb_ctrl_t * p_ctrl, uint8_t * pipe_number); fsp_err_t (*deviceStateGet)(usb_ctrl_t * p_ctrl, uint16_t * state); fsp_err_t (*dataSizeGet)(usb_ctrl_t * p_ctrl, uint32_t * data_size); fsp_err_t (*setupGet)(usb_ctrl_t * p_ctrl, usb_setup_t * setup); fsp_err_t (*otgCallbackSet)(usb_ctrl_t * p_ctrl, void * p_callback); fsp_err_t (*otgSRP)(usb_ctrl_t * p_ctrl); } usb_api_t;
typedef struct st_usb_instance { usb_ctrl_t * p_ctrl; const usb_cfg_t * p_cfg; const usb_api_t * p_api; } usb_instance_t;
typedef union { uint32_t word; } usb_sci_serialstate_t;
typedef struct { uint32_t dw_dte_rate; uint8_t b_char_format; uint8_t b_parity_type; uint8_t b_data_bits; uint8_t rsv; } usb_pcdc_linecoding_t;
typedef struct { uint16_t bdtr; uint16_t brts; uint16_t rsv; } usb_pcdc_ctrllinestate_t;